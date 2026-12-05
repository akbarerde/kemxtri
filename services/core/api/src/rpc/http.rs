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
use kemxtri_kernel::{
    clock::{Clock, SystemClock},
    message::Message,
};
use kemxtri_postgres::{Pool, Tx, error::CommandError, run};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::{ServiceBuilder, timeout::TimeoutLayer};
use tower_http::cors::CorsLayer;

use super::{Access, Command, registry};
use crate::auth::policy::SessionApp;
use crate::{auth, events::Events};

pub(crate) const RPC_TIMEOUT: Duration = Duration::from_secs(30);
const ADD_ITEM: &str = "add_inventory_item";
const SESSION_RECHECK: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub(crate) struct Rpc {
    pool: Pool,
    commands: Arc<std::collections::HashMap<&'static str, Command>>,
    events: Events,
}

pub(crate) struct Reply {
    pub(crate) status: StatusCode,
    pub(crate) body: Value,
    changed: bool,
}

impl Rpc {
    pub(crate) fn new(pool: Pool, events: Events) -> Self {
        Self {
            pool,
            commands: Arc::new(registry()),
            events,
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
            render,
        )
        .await
    }
}

pub fn router(pool: Pool, origins: Vec<HeaderValue>, events: Events) -> Router {
    Router::new()
        .route("/api/v1/rpc/{command}", post(dispatch))
        .layer(
            ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|_: BoxError| async { timed_out() }))
                .layer(TimeoutLayer::new(RPC_TIMEOUT)),
        )
        .layer(DefaultBodyLimit::max(25 * 1024 * 1024))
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
    let Ok(Path(name)) = path else {
        return rpc_error(CommandError::not_found(Message::new("error.rpc.unknown")));
    };
    execute(
        rpc,
        &name,
        headers,
        body.map(|Json(body)| body).map_err(|_| invalid_arguments()),
        false,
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
            let body = body?;
            if !body.is_object() {
                return Err(invalid_arguments());
            }
            let clock = SystemClock;
            if let Some(actor) = &actor {
                kemxtri_postgres::Audit::new(&actor.user_id, clock.now_unix_ms())
                    .set_context(tx, name)?;
            }
            match (actor.as_ref(), key) {
                (Some(actor), Some(key)) => {
                    let fingerprint = (name == ADD_ITEM)
                        .then(|| inventory_fingerprint(&body))
                        .flatten();
                    idempotent(
                        tx,
                        Replay {
                            user: &actor.user_id,
                            key,
                            command: name,
                            now: clock.now_unix_ms(),
                            fingerprint: fingerprint.as_ref().map(|hash| hash.as_slice()),
                            strict: strict_replay,
                        },
                        || (command.handler)(Some(actor), tx, body, &clock),
                    )
                }
                _ => (command.handler)(actor.as_ref(), tx, body, &clock).map(|body| Reply {
                    status: StatusCode::OK,
                    body,
                    changed: true,
                }),
            }
        })
        .await;
        let changed = result.as_ref().is_ok_and(|reply| reply.changed);
        let response = render_reply(result);
        if changed {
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

fn inventory_fingerprint(body: &Value) -> Option<[u8; 32]> {
    let input: kemxtri_inventory::ItemInput =
        serde_json::from_value(body.get("input")?.clone()).ok()?;
    Some(Sha256::digest(serde_json::to_vec(&input).ok()?).into())
}

struct Replay<'a> {
    user: &'a str,
    key: &'a str,
    command: &'a str,
    now: i64,
    fingerprint: Option<&'a [u8]>,
    strict: bool,
}

fn idempotent(
    tx: &Tx<'_>,
    Replay {
        user,
        key,
        command,
        now,
        fingerprint,
        strict,
    }: Replay<'_>,
    handle: impl FnOnce() -> Result<Value, CommandError>,
) -> Result<Reply, CommandError> {
    loop {
        // The unique index holds concurrent callers until the winner commits or rolls back.
        let claimed = tx.execute(
            "INSERT INTO system.idempotency (user_id, key, command, status, body, created_at_ms, request_fingerprint)
             VALUES ($1, $2, $3, 0, 'null'::jsonb, $4, $5)
             ON CONFLICT (user_id, key) DO NOTHING",
            &[&user, &key, &command, &now, &fingerprint],
        )?;
        if claimed == 1 {
            break;
        }
        // A separate statement sees the winner's commit. Cleanup may have removed an old row.
        if let Some(row) = tx.query_opt(
            "SELECT command, status, body, request_fingerprint FROM system.idempotency WHERE user_id = $1 AND key = $2",
            &[&user, &key],
        )? {
            let stored: Option<&[u8]> = row.try_get(3)?;
            if row.try_get::<_, &str>(0)? != command
                || (stored.is_some() && stored != fingerprint)
                || (strict && stored.is_none())
            {
                return Err(CommandError::conflict(
                    "idempotencyKey",
                    Message::new("error.rpc.idempotencyConflict"),
                ));
            }
            let code =
                u16::try_from(row.try_get::<_, i32>(1)?).map_err(CommandError::storage_failure)?;
            let status = StatusCode::from_u16(code).map_err(CommandError::storage_failure)?;
            return Ok(Reply {
                status,
                body: row.try_get(2)?,
                changed: false,
            });
        }
    }

    let (status, body) = match tx.atomically("rpc_handler", handle) {
        Ok(body) => (StatusCode::OK, body),
        Err(error) => {
            let status = status_for(&error);
            if status.is_server_error() {
                return Err(error);
            }
            (status, json!(error))
        }
    };
    tx.execute(
        "UPDATE system.idempotency SET status = $3, body = $4 WHERE user_id = $1 AND key = $2",
        &[&user, &key, &i32::from(status.as_u16()), &body],
    )?;
    Ok(Reply {
        status,
        body,
        changed: status.is_success(),
    })
}

fn rpc_error(error: CommandError) -> Response {
    (status_for(&error), Json(error)).into_response()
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
