mod archives;
mod web;

use crate::{
    auth::{bearer, digest, token},
    config::Config,
};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_organizer_core::{
    price::{PriceTable, check_table},
    protocol::{Ping, PublishPrices},
};
use kemxtri_postgres::Pool;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::json;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use uuid::Uuid;

type Error = (StatusCode, Json<serde_json::Value>);
type Reply = Result<Response, Error>;
type AnyError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone)]
struct Organizer {
    pool: Pool,
    data: Arc<PathBuf>,
    files: Arc<PathBuf>,
    site: Arc<crate::config::Site>,
}

pub fn open(dir: &Path) -> Result<Connection, AnyError> {
    let connection = Connection::open(dir.join("organizer.db"))?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")?;
    Ok(connection)
}

pub fn initialize(dir: &Path) -> Result<(), AnyError> {
    std::fs::create_dir_all(dir)?;
    let mut db = open(dir)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY) STRICT",
    )?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current: i64 = tx.query_row(
        "SELECT coalesce(max(version),0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    let steps = [
        include_str!("organizer/sql/1.sql"),
        include_str!("organizer/sql/2.sql"),
        include_str!("organizer/sql/3.sql"),
    ];
    if current > steps.len() as i64 {
        return Err("Organizer data was saved by a newer app".into());
    }
    for (index, sql) in steps.iter().enumerate().skip(usize::try_from(current)?) {
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations VALUES (?)",
            [i64::try_from(index)? + 1],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn create_device(dir: &Path, label: &str) -> Result<String, AnyError> {
    if label.trim().is_empty() {
        return Err("A device label is required".into());
    }
    let value = token();
    let mut db = open(dir)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute("DELETE FROM devices WHERE label=?", [label])?;
    tx.execute(
        "INSERT INTO devices(id,token_hash,label,created_at_ms) VALUES (?,?,?,?)",
        params![
            Uuid::now_v7().to_string(),
            digest(&value),
            label,
            SystemClock.now_unix_ms()
        ],
    )?;
    tx.commit()?;
    Ok(value)
}

pub fn router(pool: Pool, config: &Config) -> Router {
    let state = Organizer {
        pool,
        data: Arc::new(config.data_dir.clone()),
        files: Arc::new(config.files_dir.clone()),
        site: Arc::new(config.sites.organizer.clone()),
    };
    tokio::spawn(archives::jobs(state.data.clone()));
    Router::new()
        .route("/api/console/ping", get(ping))
        .route("/api/console/prices", post(publish))
        .route("/api/console/backups", get(archives::backups))
        .route("/api/console/backups/{name}", get(archives::backup))
        .route("/api/console/files", get(archives::files))
        .route("/api/console/files/{sha}", get(archives::file))
        .route("/api/organizer/prices", get(web::prices))
        .route("/api/organizer/quote", post(web::quote))
        .route("/api/organizer/contact", get(web::contact))
        .route(
            "/api/organizer/profile",
            get(web::profile).post(web::save_profile),
        )
        .route(
            "/api/organizer/language",
            get(web::language).post(web::set_language),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                response
            },
        ))
        .with_state(state)
}

fn internal(err: impl std::fmt::Display) -> Error {
    eprintln!("Organizer operation failed: {err}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error":"database"})),
    )
}

async fn blocking<T: Send + 'static>(
    operation: impl FnOnce() -> Result<T, AnyError> + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(operation)
        .await
        .map_err(internal)?
        .map_err(internal)
}

fn device(connection: &Connection, headers: &HeaderMap) -> rusqlite::Result<bool> {
    let Some(value) = bearer(headers) else {
        return Ok(false);
    };
    Ok(connection.execute(
        "UPDATE devices SET last_seen_ms=? WHERE token_hash=?",
        params![SystemClock.now_unix_ms(), digest(value)],
    )? == 1)
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Bearer")],
        Json(json!({"error":"device"})),
    )
        .into_response()
}

async fn allow_device(organizer: &Organizer, headers: HeaderMap) -> Result<bool, Error> {
    let data = organizer.data.clone();
    blocking(move || Ok(device(&open(&data)?, &headers)?)).await
}

fn latest(db: &Connection) -> Result<Option<PriceTable>, AnyError> {
    let row: Option<String> = db
        .query_row(
            "SELECT json FROM price_tables ORDER BY version DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(row.map(|value| serde_json::from_str(&value)).transpose()?)
}

async fn ping(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    if !allow_device(&organizer, headers).await? {
        return Ok(unauthorized());
    }
    let price_version = blocking(move || {
        Ok(open(&organizer.data)?.query_row(
            "SELECT MAX(version) FROM price_tables",
            [],
            |row| row.get(0),
        )?)
    })
    .await?;
    Ok(Json(Ping {
        server_time_ms: SystemClock.now_unix_ms() as f64,
        price_version,
    })
    .into_response())
}

fn invalid() -> Error {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({"key":"error.organizer.invalidRequest","params":{}})),
    )
}

async fn publish(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    input: Result<Json<PublishPrices>, axum::extract::rejection::JsonRejection>,
) -> Reply {
    if !allow_device(&organizer, headers).await? {
        return Ok(unauthorized());
    }
    let table = input.map_err(|_| invalid())?.0.table;
    if table.version == 0 {
        return Err(invalid());
    }
    blocking(move || {
        let mut db = open(&organizer.data)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(current) = latest(&tx)?.filter(|current| current.version >= table.version) {
            return Ok(if current.version == table.version && current.published_at_ms == table.published_at_ms {
                StatusCode::NO_CONTENT.into_response()
            } else {
                (StatusCode::CONFLICT,Json(json!({"key":"error.organizer.priceVersionStale","params":{"version":current.version}}))).into_response()
            });
        }
        if let Err(error) = check_table(&table) {
            return Ok(crate::error::ApiError::from(error).into_response());
        }
        tx.execute("INSERT INTO price_tables VALUES (?,?,?)",params![table.version,serde_json::to_string(&table)?,SystemClock.now_unix_ms()])?;
        tx.execute("DELETE FROM price_tables WHERE version < ?",[table.version])?;
        tx.commit()?;
        Ok(StatusCode::NO_CONTENT.into_response())
    }).await
}
