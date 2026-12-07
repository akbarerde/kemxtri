//! F02-05: Activity management for Organizer and the public Activity URLs for Main.
//!
//! Every organizer route takes the account from the session cookie and names the
//! organizer in the URL. The URL only chooses which membership Core checks: the guard
//! re-reads the active membership and the exact grant in the same transaction as the
//! work, and the Activity must belong to that organizer. A request that fails any of
//! these gets the same refusal as one for an Activity that does not exist. The public
//! routes need no session and answer only for an Activity that passes the sale gate
//! (published, public, approved organizer, ticket on sale), otherwise `404`.

// Handlers answer a refusal with a ready axum `Response` as the `Err` side so `?` can
// leave a flow early; boxing it would only add noise to every call.
#![allow(clippy::result_large_err)]

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use kemxtri_activities::{
    ActivityRecord, DraftInput, Refusal, Schedule, ScheduleError, TicketType, Timestamp,
    Visibility, parse_instant,
    store::{self, Failure, MediaKind, OnSale, Stored},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    auth,
    authorization::{TenantAction, require_tenant_permission},
    config::{Config, Site},
    rpc::{Actor, UserKind},
};

#[derive(Clone)]
struct Activities {
    pool: Pool,
    site: Arc<Site>,
}

type Reply = Result<Response, Response>;

const JSON_LIMIT: usize = 64 * 1024;

pub fn router(pool: Pool, config: &Config) -> Router {
    let state = Activities {
        pool,
        site: Arc::new(config.sites.organizer.clone()),
    };
    let media_limit = store::MAX_MEDIA_BYTES + 1;
    Router::new()
        .route(
            "/api/v1/organizers/{organizer}/activities",
            get(list)
                .post(create)
                .layer(DefaultBodyLimit::max(JSON_LIMIT)),
        )
        .route(
            "/api/v1/organizers/{organizer}/activities/{activity}",
            get(read).put(save).layer(DefaultBodyLimit::max(JSON_LIMIT)),
        )
        .route(
            "/api/v1/organizers/{organizer}/activities/{activity}/publish",
            post(publish).layer(DefaultBodyLimit::max(JSON_LIMIT)),
        )
        .route(
            "/api/v1/organizers/{organizer}/activities/{activity}/visibility",
            put(visibility).layer(DefaultBodyLimit::max(JSON_LIMIT)),
        )
        .route(
            "/api/v1/organizers/{organizer}/activities/{activity}/media/{kind}",
            get(read_media)
                .put(put_media)
                .delete(delete_media)
                .layer(DefaultBodyLimit::max(media_limit)),
        )
        .route("/api/v1/activities", get(public_list))
        .route("/api/v1/activities/{activity}", get(public_detail))
        .route(
            "/api/v1/activities/{activity}/media/{kind}",
            get(public_media),
        )
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                let headers = response.headers_mut();
                headers
                    .entry(header::CACHE_CONTROL)
                    .or_insert(HeaderValue::from_static("no-store"));
                headers.insert(
                    header::X_CONTENT_TYPE_OPTIONS,
                    HeaderValue::from_static("nosniff"),
                );
                response
            },
        ))
        .with_state(state)
}

// ---- Errors -----------------------------------------------------------------------

fn reply(status: StatusCode, key: &str, field: Option<&str>) -> Response {
    let params = field.map_or_else(|| json!({}), |field| json!({ "field": field }));
    (status, Json(json!({ "key": key, "params": params }))).into_response()
}

fn command_problem(error: CommandError) -> Response {
    match error {
        CommandError::Validation { field, text, .. } => {
            reply(StatusCode::UNPROCESSABLE_ENTITY, &text.key, Some(&field))
        }
        CommandError::Conflict { field, text, .. } => {
            reply(StatusCode::CONFLICT, &text.key, Some(&field))
        }
        CommandError::Unauthorized { .. } => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "session" })),
        )
            .into_response(),
        CommandError::Forbidden { .. } => {
            reply(StatusCode::FORBIDDEN, "error.auth.forbidden", None)
        }
        error => {
            eprintln!("Activity operation failed: {error}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "database" })),
            )
                .into_response()
        }
    }
}

fn problem(failure: Failure) -> Response {
    match failure {
        Failure::Command(error) => command_problem(error),
        Failure::Refused(refusal) => {
            let status = match refusal {
                Refusal::NotApproved => StatusCode::FORBIDDEN,
                Refusal::NotDraft | Refusal::NotPublished => StatusCode::CONFLICT,
                Refusal::NameRequired | Refusal::ScheduleRequired => {
                    StatusCode::UNPROCESSABLE_ENTITY
                }
            };
            reply(status, refusal.key(), None)
        }
        Failure::Invalid(invalid) => reply(
            StatusCode::UNPROCESSABLE_ENTITY,
            invalid.key,
            Some(invalid.field),
        ),
        Failure::Stale => reply(StatusCode::CONFLICT, "error.activities.stale", None),
        Failure::UnsupportedMedia => reply(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "error.activities.mediaUnsupported",
            None,
        ),
    }
}

fn invalid_request(field: &str) -> Response {
    reply(
        StatusCode::UNPROCESSABLE_ENTITY,
        "error.activities.invalidRequest",
        Some(field),
    )
}

fn schedule_problem(error: ScheduleError, field: &str) -> Response {
    let key = match error {
        ScheduleError::InvalidTimeZone => "error.activities.timeZone",
        ScheduleError::InvalidLocalTime => "error.activities.localTime",
        ScheduleError::EndBeforeStart => "error.activities.endBeforeStart",
    };
    reply(StatusCode::UNPROCESSABLE_ENTITY, key, Some(field))
}

fn same_origin(state: &Activities, headers: &HeaderMap) -> Result<(), Response> {
    if headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin.as_bytes() == state.site.origin.as_bytes())
    {
        Ok(())
    } else {
        Err((StatusCode::FORBIDDEN, Json(json!({ "error": "origin" }))).into_response())
    }
}

/// Any signed-in account except platform staff: a buyer opens organizers from the same
/// account, and Core decides per organizer what the account may do.
fn account(tx: &Tx<'_>, state: &Activities, headers: &HeaderMap) -> Result<Actor, CommandError> {
    let actor = auth::authenticate(tx, headers, &state.site.cookie_name("kemxtri"))?;
    if actor.kind == UserKind::Internal {
        return Err(CommandError::forbidden());
    }
    Ok(actor)
}

fn now() -> Timestamp {
    Timestamp::from_millisecond(SystemClock.now_unix_ms()).unwrap_or(Timestamp::UNIX_EPOCH)
}

fn audit(actor: &Actor) -> Audit {
    Audit::new(actor.user_id.clone(), SystemClock.now_unix_ms())
}

// ---- JSON -------------------------------------------------------------------------

fn visibility_json(visibility: Visibility) -> &'static str {
    match visibility {
        Visibility::Private => "private",
        Visibility::Public => "public",
    }
}

fn schedule_json(schedule: Option<&Schedule>) -> Value {
    let Some(schedule) = schedule else {
        return Value::Null;
    };
    json!({
        "startsAt": schedule.start_instant().to_string(),
        "startsLocal": schedule.start().datetime().to_string(),
        "endsAt": schedule.end_instant().map(|end| end.to_string()),
        "endsLocal": schedule.end().map(|end| end.datetime().to_string()),
        "timeZone": schedule.zone_name(),
    })
}

fn ticket_json(ticket: &TicketType) -> Value {
    json!({
        "name": ticket.name,
        "priceIdr": ticket.price_idr,
        "quantity": ticket.quantity,
        "saleStart": ticket.sale_start.to_string(),
        "saleEnd": ticket.sale_end.to_string(),
    })
}

fn summary_json(record: &ActivityRecord) -> Value {
    let activity = &record.activity;
    json!({
        "id": activity.scope.activity_id.to_string(),
        "organizerId": activity.scope.organizer_id.to_string(),
        "status": activity.status.as_str().to_lowercase(),
        "visibility": visibility_json(activity.visibility),
        "name": record.details.name,
        "description": record.details.description,
        "location": record.details.location,
        "venue": record.details.venue,
        "schedule": schedule_json(activity.schedule.as_ref()),
        "media": {
            "profile": record.details.has_profile_media,
            "banner": record.details.has_banner_media,
        },
        "revision": record.revision,
    })
}

/// The Activity with what the caller may do now. The flags only steer the page: each
/// action checks its own grant and rules again.
fn detail_json(
    tx: &Tx<'_>,
    actor: &Actor,
    organizer: &str,
    stored: &Stored,
) -> Result<Value, CommandError> {
    let activity = stored.record.activity.scope.activity_id.to_string();
    let allowed = |action| require_tenant_permission(tx, &actor.user_id, organizer, action).is_ok();
    let can_edit = stored.record.activity.can_edit()
        && allowed(TenantAction::EditActivity {
            organizer_id: organizer,
            activity_id: &activity,
        });
    let approval = store::verification_snapshot(tx, organizer)?;
    let blockers: Vec<&str> = match stored
        .record
        .activity
        .check_publish(&stored.record.details, approval)
    {
        Ok(()) => Vec::new(),
        Err(refusal) => vec![refusal.key()],
    };
    let can_publish = blockers.is_empty()
        && allowed(TenantAction::PublishActivity {
            organizer_id: organizer,
            activity_id: &activity,
        });
    let can_list = stored.record.activity.check_visibility(approval).is_ok()
        && allowed(TenantAction::PublishActivity {
            organizer_id: organizer,
            activity_id: &activity,
        });
    let mut body = summary_json(&stored.record);
    body["tickets"] = stored.tickets.iter().map(ticket_json).collect();
    body["can"] = json!({
        "edit": can_edit,
        "publish": can_publish,
        "changeVisibility": can_list,
        "approved": approval.is_some_and(|v| v.approved),
    });
    body["publishBlockers"] = json!(blockers);
    Ok(body)
}

// ---- Organizer routes -------------------------------------------------------------

type Body<T> = Result<Json<T>, JsonRejection>;

async fn list(
    State(state): State<Activities>,
    Path(organizer): Path<String>,
    headers: HeaderMap,
) -> Reply {
    let guarded = state.clone();
    let records = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::ListActivities {
                organizer_id: &organizer,
            },
        )?;
        store::list(tx, &organizer)
    })
    .await
    .map_err(command_problem)?;
    let activities: Vec<_> = records.iter().map(summary_json).collect();
    Ok(Json(json!({ "activities": activities })).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Create {
    #[serde(default)]
    name: String,
}

async fn create(
    State(state): State<Activities>,
    Path(organizer): Path<String>,
    headers: HeaderMap,
    body: Body<Create>,
) -> Reply {
    same_origin(&state, &headers)?;
    let Json(Create { name }) = body.map_err(|_| invalid_request("body"))?;
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| invalid_request("idempotencyKey"))?
        .to_owned();
    let guarded = state.clone();
    let created = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::CreateActivity {
                organizer_id: &organizer,
            },
        )?;
        match store::create_draft(tx, &audit(&actor), &organizer, &key, &name) {
            Ok(created) => Ok(Ok(created)),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await
    .map_err(command_problem)?
    .map_err(problem)?;
    let status = if created.replayed {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((
        status,
        Json(json!({ "id": created.activity_id.to_string() })),
    )
        .into_response())
}

async fn read(
    State(state): State<Activities>,
    Path((organizer, activity)): Path<(String, String)>,
    headers: HeaderMap,
) -> Reply {
    let guarded = state.clone();
    let body = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::ReadActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        let stored = store::get(tx, &organizer, &activity)?.ok_or_else(CommandError::forbidden)?;
        detail_json(tx, &actor, &organizer, &stored)
    })
    .await
    .map_err(command_problem)?;
    Ok(Json(body).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScheduleBody {
    start: String,
    end: Option<String>,
    time_zone: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TicketBody {
    name: String,
    price_idr: i64,
    quantity: i32,
    sale_start: String,
    sale_end: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Save {
    revision: i64,
    name: String,
    description: String,
    location: String,
    venue: String,
    schedule: Option<ScheduleBody>,
    tickets: Vec<TicketBody>,
}

fn draft_input(save: Save) -> Result<DraftInput, Response> {
    let zone = save.schedule.as_ref().map(|s| s.time_zone.as_str());
    let schedule = save
        .schedule
        .as_ref()
        .map(|s| Schedule::parse(&s.start, s.end.as_deref(), &s.time_zone))
        .transpose()
        .map_err(|error| schedule_problem(error, "schedule"))?;
    let tickets = save
        .tickets
        .iter()
        .map(|ticket| {
            Ok(TicketType {
                name: ticket.name.clone(),
                price_idr: ticket.price_idr,
                quantity: ticket.quantity,
                sale_start: parse_instant(&ticket.sale_start, zone)
                    .map_err(|error| schedule_problem(error, "tickets"))?,
                sale_end: parse_instant(&ticket.sale_end, zone)
                    .map_err(|error| schedule_problem(error, "tickets"))?,
            })
        })
        .collect::<Result<Vec<_>, Response>>()?;
    Ok(DraftInput {
        name: save.name,
        description: save.description,
        location: save.location,
        venue: save.venue,
        schedule,
        tickets,
    })
}

async fn save(
    State(state): State<Activities>,
    Path((organizer, activity)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body<Save>,
) -> Reply {
    same_origin(&state, &headers)?;
    let Json(save) = body.map_err(|_| invalid_request("body"))?;
    let revision = save.revision;
    let input = draft_input(save)?;
    let guarded = state.clone();
    let body = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        store::serialize(tx, &organizer, &activity, false)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::EditActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        match store::save_draft(tx, &audit(&actor), &organizer, &activity, revision, input) {
            Ok(stored) => Ok(Ok(detail_json(tx, &actor, &organizer, &stored)?)),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await
    .map_err(command_problem)?
    .map_err(problem)?;
    Ok(Json(body).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisibilityBody {
    visibility: String,
}

fn parse_visibility(value: &str) -> Result<Visibility, Response> {
    match value {
        "public" => Ok(Visibility::Public),
        "private" => Ok(Visibility::Private),
        _ => Err(invalid_request("visibility")),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublishBody {
    visibility: String,
    revision: i64,
}

async fn publish(
    State(state): State<Activities>,
    Path((organizer, activity)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body<PublishBody>,
) -> Reply {
    same_origin(&state, &headers)?;
    let Json(body) = body.map_err(|_| invalid_request("body"))?;
    let visibility = parse_visibility(&body.visibility)?;
    let revision = body.revision;
    let guarded = state.clone();
    let body = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        store::serialize(tx, &organizer, &activity, true)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::PublishActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        match store::publish(
            tx,
            &audit(&actor),
            &organizer,
            &activity,
            revision,
            visibility,
        ) {
            Ok(stored) => Ok(Ok(detail_json(tx, &actor, &organizer, &stored)?)),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await
    .map_err(command_problem)?
    .map_err(problem)?;
    Ok(Json(body).into_response())
}

async fn visibility(
    State(state): State<Activities>,
    Path((organizer, activity)): Path<(String, String)>,
    headers: HeaderMap,
    body: Body<VisibilityBody>,
) -> Reply {
    same_origin(&state, &headers)?;
    let Json(body) = body.map_err(|_| invalid_request("body"))?;
    let visibility = parse_visibility(&body.visibility)?;
    let guarded = state.clone();
    let body = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        store::serialize(tx, &organizer, &activity, true)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::PublishActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        match store::set_visibility(tx, &audit(&actor), &organizer, &activity, visibility) {
            Ok(stored) => Ok(Ok(detail_json(tx, &actor, &organizer, &stored)?)),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await
    .map_err(command_problem)?
    .map_err(problem)?;
    Ok(Json(body).into_response())
}

fn media_kind(kind: &str) -> Result<MediaKind, Response> {
    MediaKind::parse(kind).ok_or_else(|| {
        (StatusCode::NOT_FOUND, Json(json!({ "error": "not-found" }))).into_response()
    })
}

fn image_response(media_type: &str, bytes: Vec<u8>, cache: &'static str) -> Response {
    let mut response = bytes.into_response();
    let headers = response.headers_mut();
    if let Ok(value) = HeaderValue::from_str(media_type) {
        headers.insert(header::CONTENT_TYPE, value);
    }
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    response
}

async fn read_media(
    State(state): State<Activities>,
    Path((organizer, activity, kind)): Path<(String, String, String)>,
    headers: HeaderMap,
) -> Reply {
    let kind = media_kind(&kind)?;
    let guarded = state.clone();
    let found = run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::ReadActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        store::media(tx, &organizer, &activity, kind)
    })
    .await
    .map_err(command_problem)?;
    match found {
        Some((media_type, bytes)) => Ok(image_response(&media_type, bytes, "private, no-store")),
        None => Err((StatusCode::NOT_FOUND, Json(json!({ "error": "not-found" }))).into_response()),
    }
}

async fn put_media(
    State(state): State<Activities>,
    Path((organizer, activity, kind)): Path<(String, String, String)>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Reply {
    same_origin(&state, &headers)?;
    let kind = media_kind(&kind)?;
    let declared = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let guarded = state.clone();
    run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        store::serialize(tx, &organizer, &activity, false)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::EditActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        match store::put_media(
            tx,
            &audit(&actor),
            &organizer,
            &activity,
            kind,
            &declared,
            &bytes,
        ) {
            Ok(()) => Ok(Ok(())),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await
    .map_err(command_problem)?
    .map_err(problem)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn delete_media(
    State(state): State<Activities>,
    Path((organizer, activity, kind)): Path<(String, String, String)>,
    headers: HeaderMap,
) -> Reply {
    same_origin(&state, &headers)?;
    let kind = media_kind(&kind)?;
    let guarded = state.clone();
    run(&state.pool, move |tx| {
        let actor = account(tx, &guarded, &headers)?;
        store::serialize(tx, &organizer, &activity, false)?;
        require_tenant_permission(
            tx,
            &actor.user_id,
            &organizer,
            TenantAction::EditActivity {
                organizer_id: &organizer,
                activity_id: &activity,
            },
        )?;
        match store::delete_media(tx, &audit(&actor), &organizer, &activity, kind) {
            Ok(()) => Ok(Ok(())),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await
    .map_err(command_problem)?
    .map_err(problem)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

// ---- Public routes (Main) ---------------------------------------------------------

fn public_json(on_sale: &OnSale) -> Option<Value> {
    let activity = on_sale.activity()?;
    let tickets: Vec<Value> = on_sale
        .tickets()
        .map(|(ticket, open)| {
            json!({
                "name": ticket.name,
                "priceIdr": ticket.price_idr,
                "saleStart": ticket.sale_start.to_string(),
                "saleEnd": ticket.sale_end.to_string(),
                "onSale": open,
            })
        })
        .collect();
    Some(json!({
        "id": activity.id.to_string(),
        "name": activity.name,
        "description": activity.description,
        "location": activity.location,
        "venue": activity.venue,
        "schedule": schedule_json(Some(activity.schedule)),
        "media": {
            "profile": activity.has_profile_media,
            "banner": activity.has_banner_media,
        },
        "tickets": tickets,
    }))
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(json!({ "error": "not-found" }))).into_response()
}

async fn public_list(State(state): State<Activities>) -> Reply {
    let found = run(&state.pool, |tx| store::public(tx, None, now()))
        .await
        .map_err(command_problem)?;
    let activities: Vec<Value> = found.iter().filter_map(public_json).collect();
    Ok(Json(json!({ "activities": activities })).into_response())
}

async fn public_detail(State(state): State<Activities>, Path(activity): Path<String>) -> Reply {
    let found = run(&state.pool, move |tx| {
        store::public(tx, Some(&activity), now())
    })
    .await
    .map_err(command_problem)?;
    found
        .first()
        .and_then(public_json)
        .map(|body| Json(body).into_response())
        .ok_or_else(not_found)
}

async fn public_media(
    State(state): State<Activities>,
    Path((activity, kind)): Path<(String, String)>,
) -> Reply {
    let kind = media_kind(&kind)?;
    let found = run(&state.pool, move |tx| {
        store::public_media(tx, &activity, kind, now())
    })
    .await
    .map_err(command_problem)?;
    match found {
        Some((media_type, bytes)) => Ok(image_response(&media_type, bytes, "no-store")),
        None => Err(not_found()),
    }
}
