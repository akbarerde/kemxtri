//! The bytes of Studio's project bundles: check-in (upload) and download.
//!
//! A bundle is a project's `.kemxtri` file. It is stored content-addressed
//! (SHA-256) under `FILES_DIR/bundles/`. A check-in streams the body to a
//! temporary file while hashing it, verifies the hash and size the client
//! announced, moves the file into place, and only then records the version
//! (one transaction that checks the lock and the base). A transfer that is
//! cut off leaves nothing behind but the temporary file, which is removed,
//! so the project always keeps a readable latest bundle.

use std::{
    path::{Path as FsPath, PathBuf},
    sync::Arc,
};

use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, put},
};
use futures_util::StreamExt;
use kemxtri_kernel::{
    clock::{Clock, SystemClock},
    message::Message,
};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;

use super::{Access, Actor};
use crate::{
    auth,
    events::{Events, Topic},
    services::studio_projects::{self, CheckIn},
};

/// The biggest bundle accepted (artwork and data of one project).
const MAX_BUNDLE_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone)]
struct Bundles {
    pool: Pool,
    events: Events,
    dir: Arc<PathBuf>,
}

pub fn router(pool: Pool, events: Events, files_dir: &FsPath) -> Router {
    let dir = files_dir.join("bundles");
    let _ = std::fs::create_dir_all(&dir);
    // A temporary file left by a stopped server is never a bundle.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(".part-") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Router::new()
        .route("/api/v1/studio/bundles/{project_id}", put(check_in))
        .route(
            "/api/v1/studio/bundles/{project_id}/{version}",
            get(download),
        )
        .layer(DefaultBodyLimit::disable())
        .with_state(Bundles {
            pool,
            events,
            dir: Arc::new(dir),
        })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckInQuery {
    base_version: i64,
    #[serde(default)]
    release: bool,
    sha256: String,
    name: String,
    #[serde(default)]
    device_name: String,
}

fn authenticate(tx: &Tx<'_>, headers: &HeaderMap) -> Result<Actor, CommandError> {
    let actor = auth::authenticate(tx, headers, "")?;
    Access::Internal.authorize(Some(&actor))?;
    Ok(actor)
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_project_id(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn bundle_path(dir: &FsPath, sha: &str) -> PathBuf {
    dir.join(format!("{sha}.kemxtri"))
}

fn error_response(error: CommandError) -> Response {
    let status = match &error {
        CommandError::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        CommandError::NotFound { .. } => StatusCode::NOT_FOUND,
        CommandError::Conflict { .. } => StatusCode::CONFLICT,
        CommandError::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
        CommandError::Forbidden { .. } => StatusCode::FORBIDDEN,
        CommandError::Database { .. } | CommandError::Render { .. } => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    };
    (status, Json(error)).into_response()
}

fn invalid(key: &'static str, field: &str) -> Response {
    error_response(CommandError::validation(field, Message::new(key)))
}

/// Streams the request body into a temporary file, returning its hash and
/// size; the file is removed when anything goes wrong.
async fn receive(body: Body, temp: &FsPath) -> Result<(String, u64), CommandError> {
    let outcome = async {
        let mut file = tokio::fs::File::create(temp).await.map_err(io_failure)?;
        let mut hash = Sha256::new();
        let mut size = 0_u64;
        let mut stream = body.into_data_stream();
        while let Some(chunk) = stream.next().await {
            // A dropped connection ends here, before anything is recorded.
            let chunk = chunk.map_err(|error| {
                eprintln!("Bundle upload interrupted: {error}");
                CommandError::validation("body", Message::new("error.studio.uploadCut"))
            })?;
            size += chunk.len() as u64;
            if size > MAX_BUNDLE_BYTES {
                return Err(CommandError::validation(
                    "body",
                    Message::new("error.studio.bundleTooLarge"),
                ));
            }
            hash.update(&chunk);
            file.write_all(&chunk).await.map_err(io_failure)?;
        }
        file.flush().await.map_err(io_failure)?;
        file.sync_all().await.map_err(io_failure)?;
        Ok((hex::encode(hash.finalize()), size))
    }
    .await;
    if outcome.is_err() {
        let _ = tokio::fs::remove_file(temp).await;
    }
    outcome
}

fn io_failure(error: std::io::Error) -> CommandError {
    CommandError::storage_failure(error)
}

/// PUT `/api/v1/studio/bundles/{project_id}?baseVersion=&release=&sha256=&name=`:
/// the body is the bundle. Answers `{ "version": n }`.
async fn check_in(
    State(bundles): State<Bundles>,
    Path(project_id): Path<String>,
    Query(query): Query<CheckInQuery>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if !is_project_id(&project_id) || !is_sha256(&query.sha256) || query.base_version < 0 {
        return invalid("error.rpc.invalidArguments", "args");
    }
    // Signed in and allowed, before the body is read at all.
    let early = headers.clone();
    if let Err(error) = run(&bundles.pool, move |tx| authenticate(tx, &early).map(drop)).await {
        return error_response(error);
    }

    let temp = bundles
        .dir
        .join(format!(".part-{}", uuid::Uuid::now_v7().simple()));
    let (sha, size) = match receive(body, &temp).await {
        Ok(received) => received,
        Err(error) => return error_response(error),
    };
    if sha != query.sha256 {
        let _ = tokio::fs::remove_file(&temp).await;
        return invalid("error.studio.bundleDamaged", "sha256");
    }
    let target = bundle_path(&bundles.dir, &sha);
    if tokio::fs::metadata(&target).await.is_ok() {
        let _ = tokio::fs::remove_file(&temp).await;
    } else if let Err(error) = tokio::fs::rename(&temp, &target).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return error_response(io_failure(error));
    }

    let recorded = run(&bundles.pool, {
        let (project_id, sha) = (project_id.clone(), sha.clone());
        move |tx| {
            let actor = authenticate(tx, &headers)?;
            let clock = SystemClock;
            let audit = Audit::new(actor.user_id.clone(), clock.now_unix_ms());
            studio_projects::check_in(
                tx,
                &clock,
                &audit,
                &actor,
                &CheckIn {
                    project_id: &project_id,
                    name: &query.name,
                    base_version: query.base_version,
                    release: query.release,
                    sha256: &sha,
                    size: size as i64,
                    device_name: &query.device_name,
                },
            )
        }
    })
    .await;
    match recorded {
        Ok((version, orphans)) => {
            for orphan in orphans {
                let _ = tokio::fs::remove_file(bundle_path(&bundles.dir, &orphan)).await;
            }
            let response = Json(json!({ "version": version })).into_response();
            bundles
                .events
                .clone()
                .notify_after(response, &[Topic::Studio])
        }
        Err(error) => {
            // Not recorded: the stored file stays only if some version uses it.
            let used = run(&bundles.pool, {
                let sha = sha.clone();
                move |tx| {
                    Ok(tx
                        .query_opt(
                            "SELECT 1 FROM studio.bundles WHERE sha256 = $1 LIMIT 1",
                            &[&sha],
                        )?
                        .is_some())
                }
            })
            .await
            .unwrap_or(true);
            if !used {
                let _ = tokio::fs::remove_file(&target).await;
            }
            error_response(error)
        }
    }
}

/// GET `/api/v1/studio/bundles/{project_id}/{version}` (`latest` for the
/// newest): streams the bundle.
async fn download(
    State(bundles): State<Bundles>,
    Path((project_id, version)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let version = if version == "latest" {
        None
    } else {
        match version.parse::<i64>() {
            Ok(version) if version >= 1 => Some(version),
            _ => return invalid("error.rpc.invalidArguments", "version"),
        }
    };
    if !is_project_id(&project_id) {
        return invalid("error.rpc.invalidArguments", "projectId");
    }
    let found = run(&bundles.pool, move |tx| {
        let actor = authenticate(tx, &headers)?;
        let audit = Audit::new(actor.user_id.clone(), SystemClock.now_unix_ms());
        studio_projects::bundle(tx, &audit, &project_id, version)
    })
    .await;
    let bundle = match found {
        Ok(bundle) => bundle,
        Err(error) => return error_response(error),
    };
    let Ok(file) = tokio::fs::File::open(bundle_path(&bundles.dir, &bundle.sha256)).await else {
        return error_response(CommandError::not_found(Message::new(
            "error.studio.noBundle",
        )));
    };
    let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
    let out = response.headers_mut();
    out.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    out.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from(bundle.size as u64),
    );
    for (name, value) in [
        ("x-bundle-version", bundle.version.to_string()),
        ("x-bundle-sha256", bundle.sha256),
    ] {
        if let Ok(value) = HeaderValue::from_str(&value) {
            out.insert(header::HeaderName::from_static(name), value);
        }
    }
    response
}
