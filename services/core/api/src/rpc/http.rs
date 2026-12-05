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
use tower::{ServiceBuilder, timeout::TimeoutLayer};
use tower_http::cors::CorsLayer;

use super::{Access, Command, registry};
use crate::{auth, events::Events};

const RPC_TIMEOUT: Duration = Duration::from_secs(30);
const SESSION_RECHECK: Duration = Duration::from_secs(60);

#[derive(Clone)]
struct Rpc {
    pool: Pool,
    commands: Arc<std::collections::HashMap<&'static str, Command>>,
    events: Events,
}

struct Reply {
    status: StatusCode,
    body: Value,
    changed: bool,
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
        .with_state(Rpc {
            pool,
            commands: Arc::new(registry()),
            events,
        })
}

async fn dispatch(
    State(rpc): State<Rpc>,
    path: Result<Path<String>, PathRejection>,
    headers: HeaderMap,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    let Some((&name, &command)) = path
        .ok()
        .and_then(|Path(name)| rpc.commands.get_key_value(name.as_str()))
    else {
        return rpc_error(CommandError::not_found(Message::new("error.rpc.unknown")));
    };
    // A committed write still has to notify subscribers if the caller disconnects.
    let worker = tokio::spawn(async move {
        let reply = run(&rpc.pool, move |tx| {
            tx.batch("SET LOCAL transaction_timeout = '25s'")?;

            let actor = match command.access {
                Access::Public => None,
                _ => Some(authenticate_rpc(tx, &headers)?),
            };
            command.access.authorize(actor.as_ref())?;

            let key = idempotency_key(&headers)?;
            let Json(body) = body.map_err(|_| invalid_arguments())?;
            if !body.is_object() {
                return Err(invalid_arguments());
            }
            let clock = SystemClock;
            if let Some(actor) = &actor {
                kemxtri_postgres::Audit::new(&actor.user_id, clock.now_unix_ms())
                    .set_context(tx, name)?;
            }
            let handle = || (command.handler)(actor.as_ref(), tx, body, &clock);
            match (actor.as_ref(), key) {
                (Some(actor), Some(key)) => {
                    idempotent(tx, &actor.user_id, key, name, clock.now_unix_ms(), handle)
                }
                _ => handle().map(|body| Reply {
                    status: StatusCode::OK,
                    body,
                    changed: true,
                }),
            }
        })
        .await?;
        let response = (reply.status, Json(reply.body)).into_response();
        Ok(if reply.changed {
            rpc.events.notify_after(response, command.topics)
        } else {
            response
        })
    });
    match worker.await {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => rpc_error(error),
        Err(error) => rpc_error(CommandError::storage_failure(error)),
    }
}

/// Change events carry internal topics, so only internal accounts may listen.
fn may_listen(tx: &Tx<'_>, headers: &HeaderMap) -> Result<(), CommandError> {
    let actor = authenticate_rpc(tx, headers)?;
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
            // Ends the stream once the session is revoked, expired or disabled.
            let pool = rpc.pool.clone();
            let revoked = async move {
                loop {
                    tokio::time::sleep(SESSION_RECHECK).await;
                    let headers = headers.clone();
                    match run(&pool, move |tx| may_listen(tx, &headers)).await {
                        Ok(()) => {}
                        Err(CommandError::Unauthorized { .. } | CommandError::Forbidden { .. }) => {
                            return;
                        }
                        Err(_) => {}
                    }
                }
            };
            rpc.events.stream(revoked).into_response()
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
    Err(CommandError::validation(
        "idempotencyKey",
        Message::new("error.rpc.invalidIdempotencyKey"),
    ))
}

fn idempotent(
    tx: &Tx<'_>,
    user: &str,
    key: &str,
    command: &str,
    now: i64,
    handle: impl FnOnce() -> Result<Value, CommandError>,
) -> Result<Reply, CommandError> {
    loop {
        // The unique index holds concurrent callers until the winner commits or rolls back.
        let claimed = tx.execute(
            "INSERT INTO system.idempotency (user_id, key, command, status, body, created_at_ms)
             VALUES ($1, $2, $3, 0, 'null'::jsonb, $4)
             ON CONFLICT (user_id, key) DO NOTHING",
            &[&user, &key, &command, &now],
        )?;
        if claimed == 1 {
            break;
        }
        // A separate statement sees the winner's commit. Cleanup may have removed an old row.
        if let Some(row) = tx.query_opt(
            "SELECT command, status, body FROM system.idempotency WHERE user_id = $1 AND key = $2",
            &[&user, &key],
        )? {
            if row.try_get::<_, &str>(0)? != command {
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

fn status_for(error: &CommandError) -> StatusCode {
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

fn authenticate_rpc(tx: &Tx<'_>, headers: &HeaderMap) -> Result<super::Actor, CommandError> {
    if auth::bearer(headers).is_none() {
        return Err(CommandError::signed_out());
    }
    auth::authenticate(tx, headers, "")
}
