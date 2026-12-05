use std::{sync::Arc, time::Duration};

use axum::{
    BoxError, Json, Router,
    error_handling::HandleErrorLayer,
    extract::{
        DefaultBodyLimit, Path, State,
        rejection::{JsonRejection, PathRejection},
    },
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use hmac::{Hmac, Mac};
use kemxtri_kernel::{
    clock::{Clock, SystemClock},
    message::Message,
};
use kemxtri_postgres::{Pool, Tx, error::CommandError, run};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::{ServiceBuilder, timeout::TimeoutLayer};
use tower_http::cors::CorsLayer;

use super::{Access, Command, registry, studio};
use crate::auth::policy::SessionApp;
use crate::{auth, durable, events::Events};

pub(crate) const RPC_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) const RPC_BODY_LIMIT: usize = 25 * 1024 * 1024;
const ADD_ITEM: &str = "add_inventory_item";
const GLOBAL_SCOPE: &str = "global";
const SESSION_RECHECK: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub(crate) struct Rpc {
    pool: Pool,
    commands: Arc<std::collections::HashMap<&'static str, Command>>,
    events: Events,
    compatibility_writer: bool,
}

pub(crate) struct Reply {
    pub(crate) status: StatusCode,
    pub(crate) body: Value,
    changed: bool,
}

struct Handled {
    body: Value,
    replay_projects: Option<Vec<String>>,
    review: Option<String>,
    recovered: bool,
}

impl From<Value> for Handled {
    fn from(body: Value) -> Self {
        Self {
            body,
            replay_projects: None,
            review: None,
            recovered: false,
        }
    }
}

impl Rpc {
    pub(crate) fn new(pool: Pool, events: Events) -> Self {
        Self {
            pool,
            commands: Arc::new(registry()),
            events,
            compatibility_writer: durable::compatibility_writer(),
        }
    }

    pub(crate) async fn create_inventory_item(
        self,
        headers: HeaderMap,
        input: Result<kemxtri_inventory::ItemInput, CommandError>,
        render: impl Fn(Result<Reply, CommandError>) -> Response + Clone + Send + 'static,
    ) -> Response {
        execute(
            self,
            ADD_ITEM,
            headers,
            input.map(|input| json!({ "input": input })),
            true,
            RpcRoute::Normal,
            render,
        )
        .await
    }
}

pub fn router(pool: Pool, origins: Vec<HeaderValue>, events: Events) -> Router {
    Router::new()
        .route("/api/v1/rpc/{command}", post(dispatch))
        .route("/api/v1/studio/outbox/{command}", post(dispatch_outbox))
        .route(
            "/api/v1/studio/legacy-retirement/{command}",
            post(dispatch_legacy_retirement),
        )
        .route(
            "/api/v1/studio/wristband-delete-proof",
            post(wristband_delete_proof),
        )
        .route(
            "/api/v1/studio/project-delete-proof",
            post(project_delete_proof),
        )
        .route("/api/v1/studio/retirement-proof", post(retirement_proof))
        .route("/api/v1/studio/registrations/{command}", post(registration))
        .route(
            "/api/v1/studio/registration-receipts/{command}",
            post(registration_receipt),
        )
        .layer(
            ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|_: BoxError| async { timed_out() }))
                .layer(TimeoutLayer::new(RPC_TIMEOUT)),
        )
        .layer(DefaultBodyLimit::max(RPC_BODY_LIMIT))
        .route("/api/v1/events", get(subscribe))
        .layer(
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([Method::POST, Method::GET])
                .allow_headers([
                    header::AUTHORIZATION,
                    header::CONTENT_TYPE,
                    header::HeaderName::from_static("idempotency-key"),
                    header::HeaderName::from_static("x-device-id"),
                ]),
        )
        .with_state(Rpc::new(pool, events))
}

async fn dispatch(
    State(rpc): State<Rpc>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    dispatch_rpc(rpc, path, headers, body, RpcRoute::Normal).await
}

async fn retirement_proof(
    State(rpc): State<Rpc>,
    headers: HeaderMap,
    Json(args): Json<super::CodesRetireArgs>,
) -> Response {
    match run(&rpc.pool, move |tx| {
        tx.batch("SET LOCAL transaction_timeout = '25s'")?;
        let actor = authenticate_rpc(tx, &headers, Some(SessionApp::Studio))?;
        Access::Internal.authorize(Some(&actor))?;
        studio::retirement_proof(tx, &actor, &args, &SystemClock)
    })
    .await
    {
        Ok(proof) => Json(json!({"generationProof": proof})).into_response(),
        Err(error) => rpc_error(error),
    }
}

async fn wristband_delete_proof(
    State(rpc): State<Rpc>,
    headers: HeaderMap,
    Json(args): Json<studio::WristbandDeleteProof>,
) -> Response {
    match run(&rpc.pool, move |tx| {
        tx.batch("SET LOCAL transaction_timeout = '25s'")?;
        let actor = authenticate_rpc(tx, &headers, Some(SessionApp::Studio))?;
        Access::Internal.authorize(Some(&actor))?;
        studio::wristband_delete_proof(tx, &actor, &args, &SystemClock)
    })
    .await
    {
        Ok(studio::DeleteEvidence::Proof(proof)) => {
            Json(json!({"generationProof": proof})).into_response()
        }
        Ok(_) => Json(json!({"generationProof": null})).into_response(),
        Err(error) => rpc_error(error),
    }
}

async fn project_delete_proof(
    State(rpc): State<Rpc>,
    headers: HeaderMap,
    Json(args): Json<studio::ProjectDeleteProof>,
) -> Response {
    match run(&rpc.pool, move |tx| {
        tx.batch("SET LOCAL transaction_timeout = '25s'")?;
        let actor = authenticate_rpc(tx, &headers, Some(SessionApp::Studio))?;
        Access::Internal.authorize(Some(&actor))?;
        studio::project_delete_proof(tx, &actor, &args, &SystemClock, false)
    })
    .await
    {
        Ok(studio::DeleteEvidence::Proof(proof)) => {
            Json(json!({"generationProof": proof})).into_response()
        }
        Ok(_) => Json(json!({"generationProof": null})).into_response(),
        Err(error) => rpc_error(error),
    }
}

async fn dispatch_outbox(
    State(rpc): State<Rpc>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    dispatch_rpc(rpc, path, headers, body, RpcRoute::Outbox).await
}

async fn dispatch_legacy_retirement(
    State(rpc): State<Rpc>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    dispatch_rpc(rpc, path, headers, body, RpcRoute::LegacyRetirement).await
}

async fn registration_receipt(
    State(rpc): State<Rpc>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    dispatch_rpc(rpc, path, headers, body, RpcRoute::RegistrationReceipt).await
}

async fn registration(
    State(rpc): State<Rpc>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    dispatch_rpc(rpc, path, headers, body, RpcRoute::Registration).await
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RpcRoute {
    Normal,
    Outbox,
    LegacyRetirement,
    Registration,
    RegistrationReceipt,
}

async fn dispatch_rpc(
    rpc: Rpc,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
    route: RpcRoute,
) -> Response {
    let Ok(Path(name)) = path else {
        return rpc_error(CommandError::not_found(Message::new("error.rpc.unknown")));
    };
    execute(
        rpc,
        &name,
        headers,
        body.map(|Json(body)| body).map_err(|_| invalid_arguments()),
        false,
        route,
        |result| match result {
            Ok(reply) => (reply.status, Json(reply.body)).into_response(),
            Err(error) => rpc_error(error),
        },
    )
    .await
}

async fn execute(
    rpc: Rpc,
    name: &str,
    headers: HeaderMap,
    body: Result<Value, CommandError>,
    strict_replay: bool,
    route: RpcRoute,
    render: impl Fn(Result<Reply, CommandError>) -> Response + Clone + Send + 'static,
) -> Response {
    let Some((&name, &command)) = rpc.commands.get_key_value(name) else {
        return render(Err(CommandError::not_found(Message::new(
            "error.rpc.unknown",
        ))));
    };
    // A committed write still has to notify subscribers if the caller disconnects.
    let render_reply = render.clone();
    let worker = tokio::spawn(async move {
        let queued_refresh = !rpc.compatibility_writer && !command.topics.is_empty();
        let result = run(&rpc.pool, move |tx| {
            tx.batch("SET LOCAL transaction_timeout = '25s'")?;

            let actor = match command.access {
                Access::Public => None,
                _ => Some(authenticate_rpc(tx, &headers, command.app)?),
            };
            command.access.authorize(actor.as_ref())?;

            let key = idempotency_key(&headers)?;
            if strict_replay && key.is_none() {
                return Err(invalid_idempotency_key());
            }
            let studio_outbox_command =
                studio::requires_legacy_studio_review(name) || studio::production_command(name);
            let fresh_studio_root = studio_outbox_command
                && key
                    .and_then(studio::outbox_operation)
                    .is_some_and(|root| root.get_version_num() == 4);
            if (route == RpcRoute::Outbox) != fresh_studio_root {
                return Err(invalid_idempotency_key());
            }
            let mut body = body?;
            if !body.is_object() {
                return Err(invalid_arguments());
            }
            if route == RpcRoute::LegacyRetirement
                && (name != "codes_retire"
                    || !key
                        .and_then(studio::outbox_operation)
                        .is_some_and(|id| id.get_version_num() == 7)
                    || body["reviewOnly"] != true
                    || studio::RetirementReplay::from_request(key.unwrap_or_default(), &body)
                        .is_none())
            {
                return Err(invalid_arguments());
            }
            let registration_receipt = route == RpcRoute::RegistrationReceipt;
            if matches!(
                route,
                RpcRoute::Registration | RpcRoute::RegistrationReceipt
            ) && (!matches!(name, "codes_register" | "codes_reserve_range")
                || !key.is_some_and(|key| {
                    uuid::Uuid::parse_str(key).is_ok_and(|id| id.get_version_num() == 4)
                })
                || body["captureRetirementProof"] != true)
            {
                return Err(invalid_arguments());
            }
            body.sort_all_objects();
            let clock = SystemClock;
            if let Some(actor) = &actor {
                kemxtri_postgres::Audit::new(&actor.user_id, clock.now_unix_ms())
                    .set_context(tx, name)?;
            }
            let retirement = key
                .filter(|_| name == "codes_retire")
                .and_then(|key| studio::RetirementReplay::from_request(key, &body))
                .map(|retirement| {
                    let intent =
                        rpc_fingerprint(tx, "codes_retire_intent", &retirement.intent_body())?;
                    Ok::<_, CommandError>((retirement, intent))
                })
                .transpose()?;
            let fingerprint = if let Some((retirement, digest)) = &retirement {
                // The scope is stable even when the old client filters the requested codes again.
                if fresh_studio_root {
                    Some(*digest)
                } else {
                    mutation_fingerprint(
                        tx,
                        "codes_retire_legacy",
                        &json!(retirement.wristband_id()),
                    )?
                }
            } else if key.is_some() && !command.topics.is_empty() {
                mutation_fingerprint(tx, name, &body)?
            } else {
                None
            };
            let digest = fingerprint.as_ref().map(<[u8; 32]>::as_slice);
            let previous = actor
                .as_ref()
                .zip(key)
                .map(|(actor, key)| studio_operation_claim(tx, &actor.user_id, key, name, digest))
                .transpose()?
                .unwrap_or_default();
            let key = previous.key.as_deref().or(key);
            let production_review = studio::production_command(name)
                && !fresh_studio_root
                && !previous.rejected
                && key.and_then(studio::outbox_operation).is_some();
            let replay_project = studio::replay_project(name, &body);
            let legacy_body = (key.is_some() && studio_outbox_command).then(|| body.clone());
            let legacy_request = |key, body| {
                Ok::<_, CommandError>(studio::LegacyStudioReplay {
                    command: name,
                    key,
                    scope: GLOBAL_SCOPE,
                    body,
                    fingerprint: digest.ok_or_else(replay_conflict)?,
                })
            };
            let handle = || {
                if registration_receipt {
                    // The claim serializes with the original send. If there is no
                    // receipt, persist a no-op so a delayed send cannot register codes.
                    return Ok(Handled {
                        recovered: true,
                        ..Handled::from(cancelled_registration())
                    });
                }
                if production_review {
                    let actor = actor.as_ref().ok_or_else(CommandError::signed_out)?;
                    let reference = studio::open_production_review(
                        tx,
                        &actor.user_id,
                        key.ok_or_else(replay_conflict)?,
                        GLOBAL_SCOPE,
                        None,
                    )?;
                    return Ok(Handled {
                        review: Some(reference),
                        ..Handled::from(Value::Null)
                    });
                }
                if let Some(key) = key.filter(|key| {
                    !previous.rejected
                        && studio::outbox_operation(key)
                            .is_some_and(|root| root.get_version_num() != 4)
                }) && let Some(body) = legacy_body.as_ref().filter(|_| {
                    studio::requires_legacy_studio_review(name) && name != "codes_retire"
                }) {
                    let review = studio::recover_legacy_studio_replay(
                        tx,
                        actor.as_ref().ok_or_else(CommandError::signed_out)?,
                        &clock,
                        legacy_request(key, body)?,
                    )?;
                    return Ok(Handled {
                        body: Value::Null,
                        replay_projects: None,
                        review,
                        recovered: false,
                    });
                }
                if name == "studio_delete_facts" {
                    let args: super::StudioDeleteFactsArgs =
                        serde_json::from_value(body.clone()).map_err(|_| invalid_arguments())?;
                    let mut receipt = None;
                    if fresh_studio_root {
                        let actor = actor.as_ref().ok_or_else(CommandError::signed_out)?;
                        let key = key.ok_or_else(replay_conflict)?;
                        let root = studio::outbox_operation(key).ok_or_else(replay_conflict)?;
                        let (project, evidence) = match (&args.wristband_id, &args.project_id) {
                            (Some(wristband), None) => {
                                let project = body["sourceProjectId"].as_str();
                                let evidence = if let Some(project) = project {
                                    studio::wristband_delete_proof(
                                        tx,
                                        actor,
                                        &studio::WristbandDeleteProof {
                                            wristband_id: wristband.clone(),
                                            source_project_id: project.to_owned(),
                                            delete_root: root.to_string(),
                                        },
                                        &clock,
                                    )?
                                } else {
                                    studio::DeleteEvidence::Stale
                                };
                                (project, evidence)
                            }
                            (None, Some(project)) => {
                                let dependencies = body.get("deleteDependencies").cloned();
                                let evidence = if let Some(dependencies) = dependencies {
                                    studio::project_delete_proof(
                                        tx,
                                        actor,
                                        &studio::ProjectDeleteProof {
                                            project_id: project.clone(),
                                            delete_root: root.to_string(),
                                            delete_dependencies: serde_json::from_value(
                                                dependencies,
                                            )
                                            .map_err(|_| invalid_arguments())?,
                                        },
                                        &clock,
                                        true,
                                    )?
                                } else {
                                    studio::DeleteEvidence::Stale
                                };
                                (Some(project.as_str()), evidence)
                            }
                            _ => return Err(invalid_arguments()),
                        };
                        let supplied = body["generationProof"].as_str();
                        match evidence {
                            studio::DeleteEvidence::Proof(proof)
                                if supplied == Some(proof.as_str()) =>
                            {
                                receipt = args.wristband_id.is_some().then_some(root);
                            }
                            studio::DeleteEvidence::Empty => {
                                let project = project.ok_or_else(replay_conflict)?;
                                if let Some(id) = &args.wristband_id {
                                    studio::record_empty_delete(tx, actor, id, project, root)?;
                                }
                                return Ok(Handled {
                                    replay_projects: Some(vec![project.to_owned()]),
                                    recovered: true,
                                    ..Handled::from(Value::Null)
                                });
                            }
                            _ => {
                                let review = studio::recover_legacy_studio_replay(
                                    tx,
                                    actor,
                                    &clock,
                                    legacy_request(
                                        key,
                                        legacy_body.as_ref().ok_or_else(replay_conflict)?,
                                    )?,
                                )?;
                                return Ok(Handled {
                                    review,
                                    ..Handled::from(Value::Null)
                                });
                            }
                        }
                    }
                    let projects = studio::delete_facts_with_projects(
                        studio::StudioWriter::direct(actor.as_ref())?,
                        tx,
                        args,
                        &clock,
                        receipt.is_some() || (!fresh_studio_root && previous.rejected),
                        receipt,
                        fresh_studio_root,
                    )?;
                    return Ok(Handled {
                        body: Value::Null,
                        replay_projects: Some(projects),
                        review: None,
                        recovered: false,
                    });
                }
                if name == "codes_retire" {
                    let keep: Vec<String> = body
                        .get("keepCodes")
                        .map(|codes| {
                            serde_json::from_value(codes.clone()).map_err(|_| invalid_arguments())
                        })
                        .transpose()?
                        .unwrap_or_default();
                    let receipt = studio::DeleteReceipt::from_request(&body);
                    let mut args: super::CodesRetireArgs =
                        serde_json::from_value(body).map_err(|_| invalid_arguments())?;
                    if !keep.is_empty() {
                        let codes = args.codes.as_mut().ok_or_else(invalid_arguments)?;
                        codes.retain(|code| !keep.contains(code));
                    }
                    let projects = studio::retire_codes_with_receipt(
                        actor.as_ref(),
                        tx,
                        args,
                        &clock,
                        receipt.as_ref(),
                    )?;
                    return Ok(Handled {
                        body: Value::Null,
                        replay_projects: Some(projects),
                        review: None,
                        recovered: false,
                    });
                }
                if name == "studio_wristband_facts" {
                    let args = serde_json::from_value(body).map_err(|_| invalid_arguments())?;
                    let projects = studio::wristband_facts_with_projects(
                        studio::StudioWriter::direct(actor.as_ref())?,
                        tx,
                        args,
                        &clock,
                    )?;
                    return Ok(Handled {
                        body: Value::Null,
                        replay_projects: Some(projects),
                        review: None,
                        recovered: false,
                    });
                }
                if name == "codes_register" || name == "codes_reserve_range" {
                    let cleanup = if body["captureRetirementProof"].as_bool() == Some(true) {
                        Some((
                            body["wristbandId"]
                                .as_str()
                                .ok_or_else(invalid_arguments)?
                                .to_owned(),
                            body["projectId"]
                                .as_str()
                                .ok_or_else(invalid_arguments)?
                                .to_owned(),
                            serde_json::from_value::<Vec<String>>(body["codes"].clone())
                                .map_err(|_| invalid_arguments())?,
                        ))
                    } else {
                        None
                    };
                    let (mut result_body, projects) = if name == "codes_register" {
                        let args = serde_json::from_value(body).map_err(|_| invalid_arguments())?;
                        let (result, projects) =
                            studio::codes_register_with_projects(actor.as_ref(), tx, args, &clock)?;
                        (json!(result), projects)
                    } else {
                        let args = serde_json::from_value(body).map_err(|_| invalid_arguments())?;
                        let projects = studio::codes_reserve_range_with_projects(
                            actor.as_ref(),
                            tx,
                            args,
                            &clock,
                        )?;
                        (Value::Null, projects)
                    };
                    if let Some((wristband, project, mut codes)) = cleanup {
                        if let Some(taken) = result_body["taken"].as_array() {
                            let taken: std::collections::HashSet<_> =
                                taken.iter().filter_map(Value::as_str).collect();
                            codes.retain(|code| !taken.contains(code.as_str()));
                        }
                        let receipts = studio::rollback_retirements(
                            tx,
                            actor.as_ref().ok_or_else(CommandError::signed_out)?,
                            &wristband,
                            &project,
                            &codes,
                            &clock,
                        )?;
                        result_body["rollbackRetirements"] = json!(receipts);
                    }
                    return Ok(Handled {
                        body: result_body,
                        replay_projects: Some(projects),
                        review: None,
                        recovered: false,
                    });
                }
                if name == "production_event" {
                    let actor = actor.as_ref().ok_or_else(CommandError::signed_out)?;
                    let digest = rpc_fingerprint(tx, name, &body)?;
                    let args: super::ProductionEventArgs =
                        serde_json::from_value(body).map_err(|_| invalid_arguments())?;
                    let run_key = args.run_key.clone();
                    let replay = studio::replay_production_event(
                        tx,
                        &actor.user_id,
                        &args,
                        &digest,
                        &clock,
                        false,
                    )?;
                    let (reply, recovered) = match replay {
                        studio::ProductionReplay::New => (
                            studio::production_event(Some(actor), tx, args, &clock)?,
                            false,
                        ),
                        studio::ProductionReplay::Recorded(reply) => (reply, true),
                        studio::ProductionReplay::NeedsReview(_) => {
                            let key = key.ok_or_else(replay_conflict)?;
                            // The first retry is only a candidate. The Owner must be able
                            // to bind the archived payload even when its fingerprint differs.
                            tx.execute(
                                "UPDATE system.idempotency SET request_fingerprint = NULL
                                 WHERE user_id = $1 AND key = $2 AND scope = $3 AND status = 0",
                                &[&actor.user_id, &key, &GLOBAL_SCOPE],
                            )?;
                            let reference = studio::open_production_review(
                                tx,
                                &actor.user_id,
                                key,
                                GLOBAL_SCOPE,
                                Some(&run_key),
                            )?;
                            return Ok(Handled {
                                review: Some(reference),
                                ..Handled::from(Value::Null)
                            });
                        }
                    };
                    let reply = json!(reply);
                    if !recovered {
                        studio::record_production_report(
                            tx,
                            &run_key,
                            &actor.user_id,
                            &digest,
                            &reply,
                        )?;
                    }
                    return Ok(Handled {
                        recovered,
                        ..Handled::from(reply)
                    });
                }
                (command.handler)(actor.as_ref(), tx, body, &clock).map(Handled::from)
            };
            let reply = match (actor.as_ref(), key) {
                (Some(actor), Some(key)) => idempotent(
                    tx,
                    Replay {
                        actor,
                        key,
                        scope: GLOBAL_SCOPE,
                        command: name,
                        now: clock.now_unix_ms(),
                        fingerprint: digest,
                        production_review,
                        strict: strict_replay || registration_receipt,
                        registration_receipt,
                        retirement,
                    },
                    |cached| {
                        if studio::production_command(name) && !cached.fingerprinted {
                            return studio::open_production_review(
                                tx,
                                &actor.user_id,
                                key,
                                GLOBAL_SCOPE,
                                None,
                            )
                            .map(Some);
                        }
                        if let Some(body) = legacy_body.as_ref().filter(|_| !cached.fingerprinted) {
                            let request = legacy_request(key, body)?;
                            if !cached.body.is_null() {
                                return Err(replay_conflict());
                            }
                            return studio::recover_legacy_studio_replay(
                                tx, actor, &clock, request,
                            );
                        }
                        studio::guard_replay(
                            name,
                            tx,
                            actor,
                            &clock,
                            replay_project.as_deref(),
                            legacy_body
                                .as_ref()
                                .and_then(|body| body.get("projectId"))
                                .and_then(Value::as_str),
                            cached.replay_projects,
                            cached.fingerprinted,
                        )
                        .map(|()| None)
                    },
                    handle,
                ),
                _ => handle().map(|handled| Reply {
                    status: StatusCode::OK,
                    body: handled.body,
                    changed: !handled.recovered,
                }),
            }?;
            if queued_refresh && reply.changed {
                let claim = actor
                    .as_ref()
                    .zip(key)
                    .map(|(actor, key)| (actor.user_id.as_str(), key, GLOBAL_SCOPE));
                durable::enqueue_refresh(tx, name, &reply.body, command.topics, claim)?;
            }
            Ok(reply)
        })
        .await;
        let changed = result.as_ref().is_ok_and(|reply| reply.changed);
        let response = render_reply(result);
        if changed && !queued_refresh {
            rpc.events.notify_after(response, command.topics)
        } else {
            response
        }
    });
    match worker.await {
        Ok(response) => response,
        Err(error) => render(Err(CommandError::storage_failure(error))),
    }
}

/// Change events carry internal topics, so only internal accounts may listen.
fn may_listen(tx: &Tx<'_>, headers: &HeaderMap) -> Result<(), CommandError> {
    let actor = authenticate_rpc(tx, headers, Some(SessionApp::Console))?;
    Access::Internal.authorize(Some(&actor))
}

async fn subscribe(State(rpc): State<Rpc>, headers: HeaderMap) -> Response {
    let check = headers.clone();
    let result = tokio::time::timeout(
        RPC_TIMEOUT,
        run(&rpc.pool, move |tx| may_listen(tx, &check)),
    )
    .await;
    match result {
        Ok(Ok(())) => {
            // Recheck before disclosing each topic as well as during idle waits.
            let pool = rpc.pool.clone();
            let validate = move || {
                let headers = headers.clone();
                let pool = pool.clone();
                async move {
                    matches!(
                        tokio::time::timeout(
                            RPC_TIMEOUT,
                            run(&pool, move |tx| may_listen(tx, &headers))
                        )
                        .await,
                        Ok(Ok(()))
                    )
                }
            };
            let recheck = validate.clone();
            let revoked = async move {
                loop {
                    tokio::time::sleep(SESSION_RECHECK).await;
                    if !recheck().await {
                        return;
                    }
                }
            };
            rpc.events.stream(revoked, validate).into_response()
        }
        Ok(Err(error)) => rpc_error(error),
        Err(_) => timed_out(),
    }
}

fn timed_out() -> Response {
    rpc_error(CommandError::Database {
        message: "RPC request timed out.".into(),
        text: Message::new("error.rpc.timeout").into(),
    })
}

pub(super) fn invalid_arguments() -> CommandError {
    CommandError::validation("args", Message::new("error.rpc.invalidArguments"))
}

fn idempotency_key(headers: &HeaderMap) -> Result<Option<&str>, CommandError> {
    let mut all = headers.get_all("Idempotency-Key").iter();
    let Some(first) = all.next() else {
        return Ok(None);
    };
    if let Some(key) = first.to_str().ok().filter(|s| (1..=100).contains(&s.len()))
        && !key.trim().is_empty()
        && all.next().is_none()
    {
        return Ok(Some(key));
    }
    Err(invalid_idempotency_key())
}

fn invalid_idempotency_key() -> CommandError {
    CommandError::validation(
        "idempotencyKey",
        Message::new("error.rpc.invalidIdempotencyKey"),
    )
}

fn add_item_fingerprint(body: &Value) -> Option<[u8; 32]> {
    let input: kemxtri_inventory::ItemInput =
        serde_json::from_value(body.get("input")?.clone()).ok()?;
    // Preserve the persisted F01-04 digest used by both HTTP transports.
    let bytes = serde_json::to_vec(&input).ok()?;
    Some(Sha256::digest(bytes).into())
}

fn mutation_fingerprint(
    tx: &Tx<'_>,
    command: &str,
    body: &Value,
) -> Result<Option<[u8; 32]>, CommandError> {
    if command == ADD_ITEM {
        return Ok(add_item_fingerprint(body));
    }
    rpc_fingerprint(tx, command, body).map(Some)
}

pub(crate) fn rpc_fingerprint(
    tx: &Tx<'_>,
    command: &str,
    body: &Value,
) -> Result<[u8; 32], CommandError> {
    let key: Vec<u8> = tx.query_one(
        "SELECT decode(value, 'hex') FROM system.settings WHERE key = 'durable_work.fingerprint_v1'",
        &[],
    )?.try_get(0)?;
    let mut fingerprint =
        Hmac::<Sha256>::new_from_slice(&key).map_err(CommandError::storage_failure)?;
    fingerprint.update(b"kemxtri-rpc-v1\0");
    fingerprint.update(command.as_bytes());
    fingerprint.update(b"\0");
    fingerprint.update(body.to_string().as_bytes());
    Ok(fingerprint.finalize().into_bytes().into())
}

struct Replay<'a> {
    actor: &'a super::Actor,
    key: &'a str,
    scope: &'a str,
    command: &'a str,
    now: i64,
    fingerprint: Option<&'a [u8]>,
    production_review: bool,
    strict: bool,
    registration_receipt: bool,
    retirement: Option<(studio::RetirementReplay, [u8; 32])>,
}

struct CachedReplay<'a> {
    fingerprinted: bool,
    replay_projects: Option<Vec<String>>,
    body: &'a Value,
}

#[derive(Default)]
struct StudioOperationClaim {
    key: Option<String>,
    rejected: bool,
}

fn studio_operation_claim(
    tx: &Tx<'_>,
    actor: &str,
    key: &str,
    command: &str,
    fingerprint: Option<&[u8]>,
) -> Result<StudioOperationClaim, CommandError> {
    let Some(prefix) = studio_operation_prefix(key) else {
        return Ok(StudioOperationClaim::default());
    };
    // Studio changes the attempt suffix after a 409. Lock the root before
    // checking any older attempt or allowing a new one to enter the handler.
    tx.execute(
        "SELECT pg_advisory_xact_lock(hashtextextended('studio.operation:' || $1 || ':' || $2 || ':' || $3, 0))",
        &[&actor, &GLOBAL_SCOPE, &prefix],
    )?;
    let Some(claim) = tx.query_opt(
        "SELECT key, command, request_fingerprint, status FROM system.idempotency WHERE user_id = $1 AND scope = $2
           AND left(key, 3) = 'ob-' AND lower(left(key, 40)) = $3
           AND substr(key, 41) ~ '^[0-9]+$'
         ORDER BY (status = 0 OR status BETWEEN 200 AND 299) DESC, created_at_ms, key LIMIT 1",
        &[&actor, &GLOBAL_SCOPE, &prefix],
    )? else { return Ok(StudioOperationClaim::default()); };
    let stored: Option<&[u8]> = claim.try_get(2)?;
    if claim.try_get::<_, &str>(1)? != command || (stored.is_some() && stored != fingerprint) {
        return Err(replay_conflict());
    }
    let status: i32 = claim.try_get(3)?;
    if status == 0 || (200..300).contains(&status) {
        return Ok(StudioOperationClaim {
            key: Some(claim.try_get(0)?),
            rejected: false,
        });
    }
    // A known handler rollback permits another attempt with the same intent.
    Ok(StudioOperationClaim {
        key: None,
        rejected: stored.is_some(),
    })
}

fn studio_operation_prefix(key: &str) -> Option<String> {
    studio::outbox_operation(key).map(|root| format!("ob-{root}-"))
}

fn idempotent(
    tx: &Tx<'_>,
    Replay {
        actor,
        key,
        scope,
        command,
        now,
        fingerprint,
        production_review,
        strict,
        registration_receipt,
        retirement,
    }: Replay<'_>,
    guard: impl FnOnce(CachedReplay<'_>) -> Result<Option<String>, CommandError>,
    handle: impl FnOnce() -> Result<Handled, CommandError>,
) -> Result<Reply, CommandError> {
    let user = actor.user_id.as_str();
    let claim_fingerprint = if production_review { None } else { fingerprint };
    loop {
        // The unique index holds concurrent callers until the winner commits or rolls back.
        let claimed = tx.execute(
            "INSERT INTO system.idempotency (user_id, key, scope, command, status, body, created_at_ms, request_fingerprint)
             VALUES ($1, $2, $3, $4, 0, 'null'::jsonb, $5, $6)
             ON CONFLICT (user_id, key, scope) DO NOTHING",
            &[&user, &key, &scope, &command, &now, &claim_fingerprint],
        )?;
        if claimed == 1 {
            break;
        }
        // A separate statement sees the winner's commit. Cleanup may have removed an old row.
        if let Some(row) = tx.query_opt(
            "SELECT command, status, body, request_fingerprint, result_expired, replay_projects
             FROM system.idempotency WHERE user_id = $1 AND key = $2 AND scope = $3 FOR UPDATE",
            &[&user, &key, &scope],
        )? {
            let stored: Option<&[u8]> = row.try_get(3)?;
            if row.try_get::<_, &str>(0)? != command
                || (stored.is_some() && stored != fingerprint)
                || (strict && stored.is_none())
            {
                return Err(replay_conflict());
            }
            let code = row.try_get::<_, i32>(1)?;
            if registration_receipt && (400..500).contains(&code) {
                // The failed registration handler rolled back its savepoint.
                // The original endpoint still replays its original refusal.
                return Ok(Reply {
                    status: StatusCode::OK,
                    body: cancelled_registration(),
                    changed: false,
                });
            }
            if row.try_get::<_, bool>(4)? {
                return Err(replay_conflict());
            }
            if code == 0 && retirement.is_some() {
                break;
            }
            let status = if code == 0
                && (studio::requires_legacy_studio_review(command)
                    || studio::production_command(command))
            {
                // The claim was fenced for review before the mutating handler.
                StatusCode::OK
            } else {
                let code = u16::try_from(code).map_err(CommandError::storage_failure)?;
                StatusCode::from_u16(code).map_err(CommandError::storage_failure)?
            };
            let body = row.try_get(2)?;
            if status.is_success()
                && let Some(reference) = guard(CachedReplay {
                    fingerprinted: stored.is_some() && code != 0,
                    replay_projects: row.try_get(5)?,
                    body: &body,
                })?
            {
                return Ok(review_reply(&reference));
            }
            return Ok(Reply {
                status,
                body,
                changed: false,
            });
        }
    }

    let retirement = retirement.as_ref();
    let plan = retirement
        .map(|(retirement, intent)| retirement.plan(tx, actor, &SystemClock, intent))
        .transpose()?;
    let retirement = retirement.map(|(retirement, _)| retirement);
    if let Some(studio::RetirementPlan::Review(reference)) = plan {
        let reply = review_reply(&reference);
        tx.after_commit(move || {
            eprintln!(
                "Studio retirement review reference={reference} category=missing_studio_claim"
            );
        });
        return Ok(reply);
    }
    let dismissed = matches!(&plan, Some(studio::RetirementPlan::Dismissed(_)));
    let (status, body) = match tx.atomically("rpc_handler", || {
        let body = match (retirement, plan) {
            (_, Some(studio::RetirementPlan::Dismissed(projects))) => {
                return Ok(Handled {
                    body: Value::Null,
                    replay_projects: Some(projects),
                    review: None,
                    recovered: true,
                });
            }
            _ => handle()?,
        };
        if let Some(retirement) = retirement {
            retirement.resolve(
                tx,
                user,
                body.replay_projects.as_deref().unwrap_or_default(),
            )?;
        }
        Ok(body)
    }) {
        Ok(body) => (StatusCode::OK, body),
        Err(error) => {
            let status = status_for(&error);
            if status.is_server_error()
                || matches!(&error, CommandError::Conflict { text, .. } if matches!(text.key.as_str(), "error.studio.locked" | "error.studio.notHolder"))
            {
                return Err(error);
            }
            (status, json!(error).into())
        }
    };
    let Handled {
        body,
        replay_projects,
        review,
        recovered,
    } = body;
    if let Some(reference) = review {
        return Ok(review_reply(&reference));
    }
    tx.execute(
        "UPDATE system.idempotency SET status = $4, body = $5, replay_projects = $6
         WHERE user_id = $1 AND key = $2 AND scope = $3",
        &[
            &user,
            &key,
            &scope,
            &i32::from(status.as_u16()),
            &body,
            &replay_projects,
        ],
    )?;
    Ok(Reply {
        status,
        body,
        changed: status.is_success() && !dismissed && !recovered,
    })
}

fn review_reply(reference: &str) -> Reply {
    let error = CommandError::conflict(
        "idempotencyKey",
        Message::new("error.rpc.idempotencyConflict").with("reference", reference),
    );
    Reply {
        status: StatusCode::CONFLICT,
        body: json!(error),
        changed: false,
    }
}

fn cancelled_registration() -> Value {
    json!({"rollbackRetirements": [], "registrationCancelled": true})
}

fn replay_conflict() -> CommandError {
    CommandError::conflict(
        "idempotencyKey",
        Message::new("error.rpc.idempotencyConflict"),
    )
}

pub(crate) fn apply_legacy_studio_review(
    tx: &Tx<'_>,
    owner: &super::Actor,
    reference: &str,
    project: &str,
    reason: &str,
    mut body: Value,
    compatibility: bool,
) -> Result<Option<&'static [crate::events::Topic]>, CommandError> {
    tx.batch("SET LOCAL transaction_timeout = '25s'")?;
    let Some(binding) = tx.query_opt(
        "SELECT user_id, key, scope FROM system.studio_legacy_replays WHERE id = $1::text::uuid",
        &[&reference],
    )?
    else {
        return Ok(None);
    };
    let user: &str = binding.try_get(0)?;
    let key: &str = binding.try_get(1)?;
    let scope: &str = binding.try_get(2)?;
    let Some(claim) = tx.query_opt(
        "SELECT command FROM system.idempotency WHERE user_id = $1 AND key = $2 AND scope = $3 AND status = 0 FOR UPDATE",
        &[&user, &key, &scope],
    )? else { return Ok(None); };
    let command: &str = claim.try_get(0)?;
    let Some(review) = tx.query_opt(
        "SELECT request_fingerprint, review_generation, origin_device_id FROM system.studio_legacy_replays
         WHERE id = $1::text::uuid AND project_hint = $2 AND resolved_at IS NULL FOR UPDATE",
        &[&reference, &project],
    )?
    else {
        return Ok(None);
    };
    body.sort_all_objects();
    let digest = rpc_fingerprint(tx, command, &body)?;
    if review.try_get::<_, &[u8]>(0)? != digest {
        return Ok(None);
    }
    let Some(origin) = auth::studio_review_origin(tx, user, review.try_get(2)?)? else {
        return Ok(None);
    };
    let clock = SystemClock;
    studio::guard_legacy_generation(tx, &origin, command, &body, project, &clock)?;
    let expected: Option<Value> = review.try_get(1)?;
    if expected != Some(studio::legacy_generation(tx, command, &body, project)?) {
        return Ok(None);
    }
    kemxtri_postgres::Audit::new(&owner.user_id, clock.now_unix_ms())
        .set_context(tx, "studio_legacy_review_apply")?;
    let writer = studio::StudioWriter {
        checkout: &origin,
        audited_by: owner,
    };
    let mut projects = vec![project.to_owned()];
    let topics = match command {
        "studio_project_facts" => {
            studio::write_project_facts(
                writer,
                tx,
                serde_json::from_value(body).map_err(|_| invalid_arguments())?,
                &clock,
            )?;
            &[crate::events::Topic::Studio][..]
        }
        "studio_wristband_facts" => {
            projects = studio::wristband_facts_with_projects(
                writer,
                tx,
                serde_json::from_value(body).map_err(|_| invalid_arguments())?,
                &clock,
            )?;
            &[
                crate::events::Topic::Studio,
                crate::events::Topic::Inventory,
            ][..]
        }
        "studio_delete_facts" => {
            let args: super::StudioDeleteFactsArgs =
                serde_json::from_value(body).map_err(|_| invalid_arguments())?;
            let receipt = studio::outbox_operation(key).filter(|root| root.get_version_num() == 4);
            let wristband = args.wristband_id.clone();
            let receipt = receipt.filter(|_| wristband.is_some() && args.project_id.is_none());
            if receipt.is_some() && origin.device_id.is_none() {
                return Ok(None);
            }
            let affected =
                studio::delete_facts_with_projects(writer, tx, args, &clock, true, receipt, true)?;
            if affected.iter().any(|affected| affected != project) {
                return Err(replay_conflict());
            }
            if let Some((id, root)) = wristband.as_deref().zip(receipt) {
                // A reviewed no-op can release its parent too. The insert
                // preserves a nonempty receipt already written by the delete.
                studio::record_empty_delete(tx, &origin, id, project, root)?;
            }
            &[
                crate::events::Topic::Studio,
                crate::events::Topic::Inventory,
            ][..]
        }
        _ => return Ok(None),
    };
    tx.execute(
        "UPDATE system.studio_legacy_replays SET resolved_at = clock_timestamp(), resolved_by = $2,
           resolution_reason = $3, project_id = $4 WHERE id = $1::text::uuid",
        &[&reference, &owner.user_id, &reason, &project],
    )?;
    tx.execute(
        "UPDATE system.idempotency SET status = 200, body = 'null'::jsonb, replay_projects = $4
         WHERE user_id = $1 AND key = $2 AND scope = $3",
        &[&user, &key, &scope, &projects],
    )?;
    if !compatibility {
        durable::enqueue_refresh(tx, command, &Value::Null, topics, Some((user, key, scope)))?;
    }
    Ok(Some(topics))
}

fn rpc_error(error: CommandError) -> Response {
    let status = if matches!(&error, CommandError::Conflict { text, .. } if text.key == "error.studio.notHolder")
    {
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        status_for(&error)
    };
    (status, Json(error)).into_response()
}

pub(crate) fn status_for(error: &CommandError) -> StatusCode {
    match error {
        CommandError::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        CommandError::NotFound { .. } => StatusCode::NOT_FOUND,
        CommandError::Conflict { .. } => StatusCode::CONFLICT,
        CommandError::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
        CommandError::Forbidden { .. } => StatusCode::FORBIDDEN,
        CommandError::Database { .. } | CommandError::Render { .. } => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn authenticate_rpc(
    tx: &Tx<'_>,
    headers: &HeaderMap,
    app: Option<SessionApp>,
) -> Result<super::Actor, CommandError> {
    if auth::bearer(headers).is_none() {
        return Err(CommandError::signed_out());
    }
    auth::authenticate_app(tx, headers, "", app)
}
