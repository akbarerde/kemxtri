use std::{collections::HashMap, time::Duration};

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use kemxtri_kernel::{
    clock::{Clock, SystemClock},
    message::Message,
};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use kemxtri_studio_directory::StudioDirectory;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::watch;
use uuid::Uuid;

use crate::{
    auth::{self, policy::SessionApp},
    events::{Events, Topic},
    rpc::{Access, Actor},
    xendit_lookup::{Capture, Client, Observation},
};

const INVENTORY: &str = "core.inventory_refresh";
pub(crate) const XENDIT_CAPTURE: &str = "core.xendit_capture";
const XENDIT_LOOKUP: &str = "payments.reconcile";
const POLL: Duration = Duration::from_millis(300);

pub fn compatibility_writer() -> bool {
    crate::config::optional("KEMXTRI_COMPATIBILITY_WRITER").as_deref() == Some("true")
}

pub(crate) fn enqueue_refresh(
    tx: &Tx<'_>,
    command: &str,
    result: &serde_json::Value,
    topics: &[Topic],
    claim: Option<(&str, &str, &str)>,
) -> Result<(), CommandError> {
    let (user, key, scope) = claim.map_or((None, None, None), |(user, key, scope)| {
        (Some(user), Some(key), Some(scope))
    });
    let (event, aggregate) = match command {
        "add_inventory_item" | "update_inventory_item" => (
            "inventory.item_changed.v1",
            result
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| CommandError::database("Inventory reply has no item ID."))?,
        ),
        _ => ("rpc.changed.v1", command),
    };
    let data = json!({"topics": topics});
    tx.query_one(
        "SELECT system.enqueue_outbox($1, $2, $3, NULL, NULL, NULL, $4, $5, $6, $7)",
        &[&INVENTORY, &event, &aggregate, &data, &user, &key, &scope],
    )?;
    Ok(())
}

pub async fn forward_refreshes(pool: Pool, events: Events, mut stop: watch::Receiver<bool>) {
    let mut interval = tokio::time::interval(POLL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut revisions = HashMap::new();
    loop {
        tokio::select! {
            biased;
            _ = stop.changed() => return,
            _ = interval.tick() => {}
        }
        let current = run(&pool, |tx| {
            tx.query("SELECT topic, revision FROM system.refresh_topics", &[])?
                .iter()
                .map(|row| Ok((row.try_get::<_, String>(0)?, row.try_get::<_, i64>(1)?)))
                .collect::<Result<Vec<_>, CommandError>>()
        })
        .await;
        if let Ok(current) = current {
            for (name, revision) in current {
                let previous = revisions.insert(name.clone(), revision);
                if previous != Some(revision)
                    && let Ok(topic) =
                        serde_json::from_value::<Topic>(serde_json::Value::String(name))
                {
                    events.publish(topic);
                }
            }
        }
    }
}

#[derive(Clone)]
struct Job {
    id: String,
    token: String,
    consumer: &'static str,
    attempts: i64,
}

async fn claim(pool: &Pool, consumer: &'static str) -> Result<Option<Job>, CommandError> {
    run(pool, move |tx| {
        let row = tx.query_opt(
            "SELECT id::text, lease_token::text, attempts FROM system.claim_job($1, 30)",
            &[&consumer],
        )?;
        Ok(row.map(|row| Job {
            id: row.get(0),
            token: row.get(1),
            consumer,
            attempts: row.get(2),
        }))
    })
    .await
}

fn settle(
    tx: &Tx<'_>,
    job: &Job,
    result: &str,
    failure: Option<&str>,
) -> Result<bool, CommandError> {
    Ok(tx
        .query_one(
            "SELECT system.settle_job($1::text::uuid, $2::text::uuid,
                                  $3::text::system.job_result, $4::text::system.job_failure)",
            &[&job.id, &job.token, &result, &failure],
        )?
        .get(0))
}

async fn execute(pool: &Pool, job: Job) {
    let effect = job.clone();
    let result = run(pool, move |tx| {
        tx.batch("SET LOCAL transaction_timeout = '25s'")?;
        let changed = match effect.consumer {
            INVENTORY => tx.execute(
                "INSERT INTO system.refresh_topics (topic, revision)
                 SELECT DISTINCT topic.name, 1 FROM system.jobs j JOIN system.outbox_events e ON e.id = j.outbox_id
                 CROSS JOIN LATERAL jsonb_array_elements_text(
                   coalesce(e.data->'topics', '[\"inventory\"]'::jsonb)
                 ) AS topic(name)
                 WHERE j.id = $1::text::uuid AND e.event_type IN ('inventory.item_changed.v1', 'rpc.changed.v1')
                 ORDER BY topic.name
                 ON CONFLICT (topic) DO UPDATE SET revision = system.refresh_topics.revision + 1",
                &[&effect.id],
            )? > 0,
            XENDIT_CAPTURE => tx.query_opt(
                "SELECT system.enqueue_outbox($2, 'payments.capture_observed.v1',
                                              i.data->>'payment_id', NULL, i.id, i.id, i.data)
                 FROM system.jobs j JOIN system.inbox_events i ON i.id = j.inbox_id
                 WHERE j.id = $1::text::uuid AND i.source = 'xendit'",
                &[&effect.id, &XENDIT_LOOKUP],
            )?.is_some(),
            _ => false,
        };
        if !changed {
            return Err(CommandError::database("Invalid durable job source."));
        }
        if !settle(tx, &effect, "succeeded", None)? {
            return Err(CommandError::database("Durable job lease ended."));
        }
        Ok(())
    }).await;
    if result.is_err() {
        let reference = job.id.clone();
        let terminal = job.attempts >= 8;
        let settled = run(pool, move |tx| {
            settle(
                tx,
                &job,
                if terminal { "failed" } else { "retry" },
                Some("transient"),
            )
        })
        .await;
        if matches!(settled, Ok(true)) {
            eprintln!(
                "Durable job reference={reference} action={}",
                if terminal { "review" } else { "retry" }
            );
        }
    }
}

async fn lookup(pool: &Pool, job: Job, client: Client) {
    let id = job.id.clone();
    let source = run(pool, move |tx| {
        let row = tx.query_one(
            "SELECT e.data, i.account_ref FROM system.jobs j
             JOIN system.outbox_events e ON e.id = j.outbox_id
             JOIN system.inbox_events i ON i.id = e.causation_id
             WHERE j.id = $1::text::uuid AND i.source = 'xendit'
               AND e.event_type = 'payments.capture_observed.v1'",
            &[&id],
        )?;
        let capture: Capture =
            serde_json::from_value(row.try_get(0)?).map_err(CommandError::storage_failure)?;
        Ok((capture, row.try_get::<_, String>(1)?))
    })
    .await;
    let observation = match source {
        Ok((capture, merchant)) => {
            tokio::task::spawn_blocking(move || client.observe(capture, &merchant))
                .await
                .unwrap_or(Observation::Unavailable)
        }
        Err(_) => Observation::Unavailable,
    };
    let reference = job.id.clone();
    let settled = run(pool, move |tx| {
        let (state, failure, outcome) = match observation {
            Observation::Matched => ("succeeded", None, "matched"),
            Observation::Mismatch => ("failed", Some("rejected"), "mismatch"),
            Observation::Unavailable if job.attempts >= 8 => {
                ("failed", Some("provider_outcome_unknown"), "unavailable")
            }
            Observation::Unavailable => ("retry", Some("transient"), "unavailable"),
        };
        if !settle(tx, &job, state, failure)? {
            return Ok(None);
        }
        tx.execute(
            "UPDATE system.jobs SET provider_observation = $2 WHERE id = $1::text::uuid",
            &[&job.id, &outcome],
        )?;
        Ok(Some(outcome))
    })
    .await;
    if let Ok(Some(outcome @ ("unavailable" | "mismatch"))) = settled {
        eprintln!("Provider lookup reference={reference} outcome={outcome}");
    }
}

pub async fn consume(pool: Pool, mut stop: watch::Receiver<bool>) {
    let provider = Client::configured();
    let mut interval = tokio::time::interval(POLL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = stop.changed() => return,
            _ = interval.tick() => {}
        }
        for consumer in [INVENTORY, XENDIT_CAPTURE] {
            match claim(&pool, consumer).await {
                Ok(Some(job)) => execute(&pool, job).await,
                Ok(None) => {}
                Err(_) => eprintln!("Durable job claim failed consumer={consumer}"),
            }
        }
        if let Some(client) = &provider {
            match claim(&pool, XENDIT_LOOKUP).await {
                Ok(Some(job)) => lookup(&pool, job, client.clone()).await,
                Ok(None) => {}
                Err(_) => eprintln!("Provider lookup claim failed"),
            }
        }
    }
}

pub fn operations(pool: Pool, events: Events) -> Router {
    Router::new()
        .route("/api/v1/operations/jobs/{id}", get(job_status))
        .route("/api/v1/operations/jobs/{id}/replay", post(replay_job))
        .route(
            "/api/v1/operations/studio-retirements/{id}/dismiss",
            post(dismiss_retirement),
        )
        .route(
            "/api/v1/operations/studio-retirements/{id}/retire",
            post(retire_reviewed),
        )
        .layer(DefaultBodyLimit::max(1024))
        .route(
            "/api/v1/operations/studio-legacy-replays/{id}/acknowledge",
            post(acknowledge_legacy)
                .layer(DefaultBodyLimit::max(crate::rpc::RPC_BODY_LIMIT + 4096)),
        )
        .route(
            "/api/v1/operations/studio-legacy-replays/{id}/apply",
            post(apply_legacy).layer(DefaultBodyLimit::max(crate::rpc::RPC_BODY_LIMIT + 4096)),
        )
        .layer(Extension(events))
        .with_state(pool)
}

fn owner_actor(tx: &Tx<'_>, headers: &HeaderMap) -> Result<Actor, CommandError> {
    if auth::bearer(headers).is_none() {
        return Err(CommandError::signed_out());
    }
    let actor = auth::authenticate_app(tx, headers, "", Some(SessionApp::Console))?;
    Access::Owner.authorize(Some(&actor))?;
    Ok(actor)
}

pub(crate) fn owner(tx: &Tx<'_>, headers: &HeaderMap) -> Result<String, CommandError> {
    Ok(owner_actor(tx, headers)?.user_id)
}

async fn job_status(
    State(pool): State<Pool>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let reference = id.to_string();
    let status = run(&pool, move |tx| {
        owner(tx, &headers)?;
        let row = tx.query_opt(
            "SELECT state::text, failure::text, attempts, provider_observation FROM system.jobs WHERE id = $1::text::uuid
             UNION ALL
             SELECT 'review', 'fingerprint_conflict', 0::bigint, NULL FROM system.inbox_events
             WHERE id = $1::text::uuid AND conflict_at IS NOT NULL
             UNION ALL
             SELECT CASE WHEN resolved_at IS NULL THEN 'review' ELSE 'resolved' END,
                    'missing_studio_claim', 0::bigint, NULL FROM system.studio_retirements
             WHERE id = $1::text::uuid AND review_opened_at IS NOT NULL
             UNION ALL
             SELECT CASE WHEN resolved_at IS NULL THEN 'review' ELSE 'resolved' END,
                    'unproven_studio_ack', 0::bigint, NULL FROM system.studio_legacy_replays WHERE id = $1::text::uuid",
            &[&reference],
        )?;
        Ok(row.map(|row| {
            let mut result = json!({"reference": reference, "state": row.get::<_, String>(0),
                "category": row.get::<_, Option<String>>(1), "attempts": row.get::<_, i64>(2)});
            if let Some(observation) = row.get::<_, Option<String>>(3) {
                result["observation"] = json!(observation);
            }
            result
        }))
    })
    .await;
    match status {
        Ok(Some(data)) => Json(data).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => operation_error(error),
    }
}

#[derive(Deserialize)]
struct ReplayRequest {
    reason: String,
}

impl ReplayRequest {
    fn validated_reason(self) -> Option<String> {
        let reason = self.reason.trim();
        ((1..=200).contains(&reason.chars().count()) && !reason.chars().any(char::is_control))
            .then(|| reason.to_owned())
    }
}

async fn replay_job(
    State(pool): State<Pool>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ReplayRequest>,
) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(reason) = body.validated_reason() else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let reference = id.to_string();
    let replayed = run(&pool, move |tx| {
        let actor = owner(tx, &headers)?;
        let changed = tx.execute(
            "UPDATE system.jobs SET state = 'pending', available_at = clock_timestamp(), attempts = 0
             WHERE id = $1::text::uuid AND state = 'failed'
               AND ((consumer IN ($2, $3) AND failure <> 'provider_outcome_unknown') OR consumer = $4)",
            &[&reference, &INVENTORY, &XENDIT_CAPTURE, &XENDIT_LOOKUP],
        )?;
        if changed == 1 {
            tx.execute(
                "INSERT INTO system.job_replays (job_id, actor_id, reason) VALUES ($1::text::uuid, $2, $3)",
                &[&reference, &actor, &reason],
            )?;
        }
        Ok(changed == 1)
    }).await;
    match replayed {
        Ok(true) => StatusCode::ACCEPTED.into_response(),
        Ok(false) => StatusCode::CONFLICT.into_response(),
        Err(error) => operation_error(error),
    }
}

/// An Owner may close an unverifiable legacy intent without reapplying it.
async fn dismiss_retirement(
    State(pool): State<Pool>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ReplayRequest>,
) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(reason) = body.validated_reason() else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let reference = id.to_string();
    let dismissed = run(&pool, move |tx| {
        let actor = owner_actor(tx, &headers)?;
        let Some(review) = tx.query_opt(
            "SELECT replay_projects FROM system.studio_retirements
             WHERE id = $1::text::uuid AND review_opened_at IS NOT NULL AND resolved_at IS NULL FOR UPDATE",
            &[&reference],
        )? else { return Ok(false); };
        let audit = Audit::new(&actor.user_id, SystemClock.now_unix_ms());
        let directory = StudioDirectory::new(tx, &audit);
        for project in review.try_get::<_, Vec<String>>(0)? {
            // Resolution is an Owner operation. Keep the project serialized
            // without requiring the Owner to take another user's checkout.
            directory.guard_project(&project)?;
        }
        Ok(tx.execute(
            "UPDATE system.studio_retirements SET resolved_at = clock_timestamp(),
                 resolved_by = $2, resolution_reason = $3, resolution = 'dismissed'
             WHERE id = $1::text::uuid AND review_opened_at IS NOT NULL AND resolved_at IS NULL",
            &[&reference, &actor.user_id, &reason],
        )? == 1)
    })
    .await;
    match dismissed {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::CONFLICT.into_response(),
        Err(error) => operation_error(error),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StudioResolution {
    reason: String,
    project_id: String,
}

impl StudioResolution {
    fn parsed(self) -> Option<(String, String)> {
        let project = self.project_id;
        let reason = ReplayRequest {
            reason: self.reason,
        }
        .validated_reason()?;
        (!project.is_empty() && project.len() <= 255 && !project.chars().any(char::is_control))
            .then_some((project, reason))
    }
}

async fn retire_reviewed(
    State(pool): State<Pool>,
    Extension(events): Extension<Events>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<StudioResolution>,
) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some((project, reason)) = body.parsed() else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let compatibility = compatibility_writer();
    let result = run(&pool, move |tx| {
        let actor = owner_actor(tx, &headers)?;
        let audit = Audit::new(&actor.user_id, SystemClock.now_unix_ms());
        let reference = id.to_string();
        let Some(review) = tx.query_opt(
            "SELECT wristband_id, review_generation, review_scope, replay_projects FROM system.studio_retirements
             WHERE id = $1::text::uuid AND review_opened_at IS NOT NULL AND resolved_at IS NULL FOR UPDATE",
            &[&reference],
        )? else { return Ok(false); };
        if !review.try_get::<_, Vec<String>>(3)?.contains(&project) {
            return Ok(false);
        }
        StudioDirectory::new(tx, &audit).guard_project(&project)?;
        let wristband: &str = review.try_get(0)?;
        crate::rpc::guard_wristband(tx, wristband)?;
        let band = tx.query_opt(
            "SELECT project_id FROM studio.wristbands WHERE id = $1 FOR UPDATE",
            &[&wristband],
        )?;
        let current = crate::rpc::retirement_scope(tx, wristband)?;
        if Some(current.as_str()) != review.try_get::<_, Option<&str>>(2)?
            || band.as_ref().map(|row| row.try_get::<_, &str>(0)).transpose()?
                .is_some_and(|band_project| band_project != project)
        {
            return Ok(false);
        }
        let snapshot: serde_json::Value = review.try_get(1)?;
        let n = snapshot.as_array().map_or(0, Vec::len) as u64;
        if n == 0 {
            return Ok(false);
        }
        audit.set_context(tx, "studio_retirement_review")?;
        let changed = tx.execute(
            "UPDATE studio.issued_codes c SET status = 'retired', retired_at_ms = $4, changed_by = $5
             FROM jsonb_to_recordset($1) AS snapshot(id UUID, version TEXT, project TEXT)
             WHERE c.audit_ref = snapshot.id AND c.xmin::text = snapshot.version AND c.status = 'active'
               AND c.wristband_id = $2 AND c.project_id = $3 AND snapshot.project = $3",
            &[&snapshot, &wristband, &project, &audit.at_ms, &actor.user_id],
        )?;
        if changed != n {
            return Err(CommandError::conflict("projectId", Message::new("error.rpc.idempotencyConflict")));
        }
        tx.execute(
            "UPDATE system.studio_retirements SET resolved_at = clock_timestamp(),
                 resolved_by = $2, resolution_reason = $3, resolution = 'retired' WHERE id = $1::text::uuid",
            &[&reference, &actor.user_id, &reason],
        )?;
        if compatibility {
            events.publish_after_commit(tx, &[Topic::Studio]);
        } else {
            enqueue_refresh(tx, "studio_retirement_review", &serde_json::Value::Null, &[Topic::Studio], None)?;
        }
        Ok(true)
    }).await;
    resolution_result(result)
}

async fn acknowledge_legacy(
    State(pool): State<Pool>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<StudioAcknowledgement>,
) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(reason) = (ReplayRequest {
        reason: body.reason,
    })
    .validated_reason() else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let result = run(&pool, move |tx| {
        let actor = owner_actor(tx, &headers)?;
        let audit = Audit::new(&actor.user_id, SystemClock.now_unix_ms());
        let reference = id.to_string();
        let Some(candidate) = tx.query_opt(
            "SELECT i.command, r.project_hint, r.required_project
             FROM system.studio_legacy_replays r JOIN system.idempotency i USING (user_id, key, scope)
             WHERE r.id = $1::text::uuid AND r.resolved_at IS NULL",
            &[&reference],
        )? else { return Ok(false); };
        let command: &str = candidate.try_get(0)?;
        if crate::rpc::production_command(command) {
            let Some(request) = body.request.filter(|_| body.project_id.is_none()) else {
                return Ok(false);
            };
            return crate::rpc::resolve_production_review(tx, &actor, &reference, &reason, request, false);
        }
        let Some((project, _)) = (StudioResolution {
            reason: reason.clone(),
            project_id: body.project_id.unwrap_or_default(),
        }).parsed() else { return Ok(false); };
        let known: bool = tx.query_one(
            "SELECT EXISTS(SELECT FROM studio.projects WHERE id = $1)
                 OR EXISTS(SELECT FROM audit.audit_logs WHERE target_type = 'studio.projects' AND target_ref->>'id' = $1)",
            &[&project],
        )?.try_get(0)?;
        if !known || candidate.try_get::<_, Option<&str>>(2)?.is_some_and(|required| required != project) {
            return Ok(false);
        }
        let directory = StudioDirectory::new(tx, &audit);
        if matches!(command, "studio_project_facts" | "studio_wristband_facts")
            && candidate.try_get::<_, Option<&str>>(1)? != Some(&project)
        {
            return Ok(false);
        }
        directory.guard_project(&project)?;
        Ok(tx.execute(
            "UPDATE system.studio_legacy_replays SET resolved_at = clock_timestamp(),
                 resolved_by = $2, resolution_reason = $3, project_id = $4
             WHERE id = $1::text::uuid AND resolved_at IS NULL",
            &[&reference, &actor.user_id, &reason, &project],
        )? == 1)
    }).await;
    resolution_result(result)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StudioAcknowledgement {
    reason: String,
    project_id: Option<String>,
    request: Option<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StudioApply {
    reason: String,
    project_id: Option<String>,
    request: serde_json::Value,
}

async fn apply_legacy(
    State(pool): State<Pool>,
    Extension(events): Extension<Events>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<StudioApply>,
) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(reason) = (ReplayRequest {
        reason: body.reason,
    })
    .validated_reason() else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let project = match body.project_id {
        Some(project_id) => match (StudioResolution {
            project_id,
            reason: reason.clone(),
        })
        .parsed()
        {
            Some((project, _)) => Some(project),
            None => return StatusCode::UNPROCESSABLE_ENTITY.into_response(),
        },
        None => None,
    };
    let compatibility = compatibility_writer();
    let result = run(&pool, move |tx| {
        let actor = owner_actor(tx, &headers)?;
        let reference = id.to_string();
        let topics = if let Some(project) = project {
            crate::rpc::apply_legacy_studio_review(
                tx,
                &actor,
                &reference,
                &project,
                &reason,
                body.request,
                compatibility,
            )?
        } else if crate::rpc::resolve_production_review(
            tx,
            &actor,
            &reference,
            &reason,
            body.request,
            true,
        )? {
            let topics = &[Topic::Studio, Topic::Inventory, Topic::Finance][..];
            if !compatibility {
                enqueue_refresh(
                    tx,
                    "studio_legacy_review_apply",
                    &serde_json::Value::Null,
                    topics,
                    None,
                )?;
            }
            Some(topics)
        } else {
            None
        };
        if compatibility && let Some(topics) = topics {
            events.publish_after_commit(tx, topics);
        }
        Ok(topics.is_some())
    })
    .await;
    resolution_result(result)
}

fn resolution_result(result: Result<bool, CommandError>) -> Response {
    match result {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => StatusCode::CONFLICT.into_response(),
        Err(error) => operation_error(error),
    }
}

pub(crate) fn operation_error(error: CommandError) -> Response {
    match error {
        CommandError::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
        CommandError::Forbidden { .. } => StatusCode::FORBIDDEN,
        CommandError::Conflict { .. } => StatusCode::CONFLICT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
    .into_response()
}
