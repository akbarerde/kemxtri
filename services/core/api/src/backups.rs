//! Server backups and their download routes.
//!
//! Every night from 02:00 Asia/Jakarta (the first tick that finds the day's
//! backup missing makes it), `pg_dump -Fc` writes
//! `DATA_DIR/backups/kemxtri-<date>.dump` (one consistent snapshot, even
//! while people write) and then `files-<date>.json`. The dump and the
//! bundle list share a PostgreSQL snapshot. Each retained backup has its
//! own links to the bundle bytes, independent of Studio's version history.
//!
//! An Owner's Console pulls them: `backups_list` and `files_since` (RPC) say
//! what exists; `GET /api/v1/backups/{name}` and `GET /api/v1/files/{sha}`
//! stream the bytes, with `Range` support so a cut transfer resumes.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
    time::Duration,
};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path as UrlPath, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Pool, Tx, error::CommandError, run};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::{Date, OffsetDateTime, UtcOffset};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::watch;
use tokio_util::io::ReaderStream;

use crate::{
    auth,
    bundle_store::is_sha256,
    config::Config,
    rpc::{Access, Actor},
};

/// Backups kept of each kind.
const KEPT: usize = 14;
/// Files per `files_since` page.
const PAGE: usize = 500;
/// Jakarta has no daylight saving: always UTC+7.
const JAKARTA_HOURS: i8 = 7;
/// The hour (Jakarta) from which the day's backup is due.
const BACKUP_HOUR: u8 = 2;
/// After a failed backup, the next try waits this long.
const RETRY_AFTER: Duration = Duration::from_secs(30 * 60);

#[derive(Clone)]
struct Dirs {
    backups: PathBuf,
    files: PathBuf,
}

static DIRS: OnceLock<Dirs> = OnceLock::new();

fn dirs() -> Option<&'static Dirs> {
    DIRS.get()
}

/// Remembers where the backups and the file store are; the RPC commands
/// read them from here.
pub fn configure(config: &Config) {
    let backups = config.data_dir.join("backups");
    let _ = fs::create_dir_all(&backups);
    let _ = DIRS.set(Dirs {
        backups,
        files: config.files_dir.clone(),
    });
}

// ---- names -----------------------------------------------------------------

fn dump_name(date: &str) -> String {
    format!("kemxtri-{date}.dump")
}

fn manifest_name(date: &str) -> String {
    format!("files-{date}.json")
}

/// `kemxtri-2026-11-30.dump` or `files-2026-11-30.json`: the only names the
/// download route serves.
fn is_backup_name(name: &str) -> bool {
    let Some(date) = name
        .strip_prefix("kemxtri-")
        .and_then(|rest| rest.strip_suffix(".dump"))
        .or_else(|| {
            name.strip_prefix("files-")
                .and_then(|rest| rest.strip_suffix(".json"))
        })
    else {
        return false;
    };
    date.len() == 10
        && date.bytes().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

fn jakarta(now: OffsetDateTime) -> OffsetDateTime {
    now.to_offset(UtcOffset::from_hms(JAKARTA_HOURS, 0, 0).unwrap_or(UtcOffset::UTC))
}

fn date_text(date: Date) -> String {
    date.to_string()
}

// ---- the file store listing --------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct StoredFile {
    pub sha256: String,
    #[cfg_attr(feature = "client-types", specta(type = specta_typescript::Number))]
    pub size: i64,
}

/// The file store's content-addressed files, sorted by SHA-256.
pub(crate) fn stored_files(files: &Path) -> std::io::Result<Vec<StoredFile>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(files.join("bundles"))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(sha) = name.strip_suffix(".kemxtri") else {
            continue;
        };
        if !is_sha256(sha) {
            continue;
        }
        let meta = entry.metadata()?;
        if meta.is_file() {
            found.push(StoredFile {
                sha256: sha.to_owned(),
                size: meta.len() as i64,
            });
        }
    }
    found.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    Ok(found)
}

fn file_path(files: &Path, sha: &str) -> PathBuf {
    files.join("bundles").join(format!("{sha}.kemxtri"))
}

// ---- the job ---------------------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    created_at_ms: i64,
    dump: String,
    dump_sha256: String,
    dump_size: i64,
    files: Vec<StoredFile>,
}

fn pg_environment(
    config: &postgres::Config,
) -> Result<Vec<(&'static str, String)>, axum::BoxError> {
    let hosts = config
        .get_hosts()
        .iter()
        .map(|host| match host {
            postgres::config::Host::Tcp(host) => host.clone(),
            #[cfg(unix)]
            postgres::config::Host::Unix(path) => path.display().to_string(),
        })
        .collect::<Vec<_>>();
    let join = |values: Vec<String>| values.join(",");
    let mut env = vec![
        ("PGHOST", join(hosts)),
        (
            "PGHOSTADDR",
            join(
                config
                    .get_hostaddrs()
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            ),
        ),
        (
            "PGPORT",
            join(config.get_ports().iter().map(ToString::to_string).collect()),
        ),
    ];
    if let Some(password) = config.get_password() {
        env.push(("PGPASSWORD", std::str::from_utf8(password)?.to_owned()));
    }
    Ok(env)
}

fn sha256_of(path: &Path) -> std::io::Result<(String, u64)> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut size = 0;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((hex::encode(hash.finalize()), size))
}

enum BackupResult {
    Published,
    AlreadyComplete,
    Busy,
}

/// Writes the day's dump and file list, then drops the oldest beyond
/// [`KEPT`].
fn make_backup(
    database_url: &str,
    dirs: &Dirs,
    date: &str,
    now_ms: i64,
) -> Result<BackupResult, axum::BoxError> {
    let config: postgres::Config = database_url.parse()?;
    let mut client = config.connect(postgres::NoTls)?;
    let mut tx = client
        .build_transaction()
        .isolation_level(postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()?;
    let locked: bool = tx
        .query_one("SELECT pg_try_advisory_xact_lock(4210)", &[])?
        .try_get(0)?;
    let manifest_path = dirs.backups.join(manifest_name(date));
    let dump_path = dirs.backups.join(dump_name(date));
    if dump_path.is_file() && manifest_path.is_file() {
        return Ok(BackupResult::AlreadyComplete);
    }
    if !locked {
        return Ok(BackupResult::Busy);
    }

    fs::create_dir_all(&dirs.backups)?;
    // A stopped job can leave its unpublished directory. No other backup
    // writer holds the database lock while these staging files are removed.
    for entry in fs::read_dir(&dirs.backups)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with(".part-") {
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
    }
    let staging = tempfile::Builder::new()
        .prefix(".part-backup-")
        .tempdir_in(&dirs.backups)?;
    let archive = staging.path().join("bundles");
    fs::create_dir(&archive)?;
    let session = tx.query_one(
        "SELECT pg_export_snapshot(), current_database(), current_user::text",
        &[],
    )?;
    let snapshot: &str = session.try_get(0)?;
    let db: &str = session.try_get(1)?;
    let user: &str = session.try_get(2)?;
    let refs = tx.query(
        "SELECT DISTINCT sha256, size FROM studio.bundles ORDER BY sha256",
        &[],
    )?;
    let mut files = Vec::with_capacity(refs.len());
    for row in refs {
        let sha: String = row.try_get(0)?;
        let size: i64 = row.try_get(1)?;
        if !is_sha256(&sha) || size < 0 {
            return Err("Invalid bundle metadata in the database".into());
        }
        let source = file_path(&dirs.files, &sha);
        let saved = archive.join(format!("{sha}.kemxtri"));
        match fs::hard_link(&source, &saved) {
            Ok(()) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::CrossesDevices | std::io::ErrorKind::Unsupported
                ) =>
            {
                fs::copy(&source, &saved)
                    .map_err(|error| format!("Cannot archive bundle {sha}: {error}"))?;
            }
            Err(e) => return Err(format!("Cannot archive bundle {sha}: {e}").into()),
        }
        let (actual_sha, actual_size) = sha256_of(&saved)?;
        if actual_sha != sha || actual_size != size as u64 {
            return Err(format!("Bundle {sha} is damaged").into());
        }
        files.push(StoredFile { sha256: sha, size });
    }

    let dump = staging.path().join(dump_name(date));
    let program = std::env::var("PG_DUMP").unwrap_or_else(|_| "pg_dump".to_owned());
    let output = Command::new(&program)
        .args(["--format=custom", "--snapshot", snapshot, "--file"])
        .arg(&dump)
        .envs(pg_environment(&config)?)
        .env("PGUSER", user)
        .env("PGDATABASE", db)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "pg_dump failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    let (dump_sha256, dump_size) = sha256_of(&dump)?;
    let manifest = Manifest {
        created_at_ms: now_ms,
        dump: dump_name(date),
        dump_sha256,
        dump_size: dump_size as i64,
        files,
    };
    let json = staging.path().join(manifest_name(date));
    fs::write(&json, serde_json::to_vec_pretty(&manifest)?)?;

    // The manifest publishes the set. Replace any unpublished files left
    // by a previous crash before making this snapshot visible to readers.
    if manifest_path.exists() {
        fs::remove_file(&manifest_path)?;
    }
    let bundles = dirs.backups.join(format!("files-{date}"));
    if bundles.exists() {
        fs::remove_dir_all(&bundles)?;
    }
    fs::rename(archive, bundles)?;
    fs::rename(dump, dump_path)?;
    fs::rename(json, manifest_path)?;
    prune(&dirs.backups);
    tx.commit()?;
    Ok(BackupResult::Published)
}

/// Dates that have a backup of this kind, oldest first.
fn dates_of(backups: &Path, prefix: &str, suffix: &str) -> Vec<String> {
    let mut dates: Vec<String> = fs::read_dir(backups)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            is_backup_name(&name).then_some(())?;
            name.strip_prefix(prefix)?
                .strip_suffix(suffix)
                .map(str::to_owned)
        })
        .collect();
    dates.sort();
    dates
}

fn prune(backups: &Path) {
    let dates = dates_of(backups, "files-", ".json");
    for date in dates.iter().take(dates.len().saturating_sub(KEPT)) {
        if fs::remove_file(backups.join(manifest_name(date))).is_ok() {
            let _ = fs::remove_file(backups.join(dump_name(date)));
            let _ = fs::remove_dir_all(backups.join(format!("files-{date}")));
        }
    }
}

/// Whether today's backup is still to be made: it is past 02:00 in Jakarta
/// and the dump and its file list are not both there.
fn due(dirs: &Dirs, now: OffsetDateTime) -> Option<String> {
    let local = jakarta(now);
    if local.hour() < BACKUP_HOUR {
        return None;
    }
    let date = date_text(local.date());
    let done = dirs.backups.join(dump_name(&date)).is_file()
        && dirs.backups.join(manifest_name(&date)).is_file();
    (!done).then_some(date)
}

/// The nightly job. `HUB_JOBS_NOW=<seconds>` (honoured only when both sites
/// are local) makes one backup that many seconds after the start, whatever
/// the time, so a backup can be taken while a script writes.
pub fn spawn_job(
    config: &Config,
    process: &'static str,
    mut stop: watch::Receiver<bool>,
) -> tokio::task::JoinHandle<()> {
    let database_url = config.database_url.clone();
    let immediate = std::env::var("HUB_JOBS_NOW")
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|_| config.sites.organizer.is_local() && config.sites.marketplace.is_local());
    tokio::spawn(async move {
        let Some(dirs) = dirs().cloned() else { return };
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut forced = false;
        if let Some(seconds) = immediate {
            tokio::select! {
                biased;
                _ = stop.changed() => return,
                _ = tokio::time::sleep(Duration::from_secs(seconds)) => {}
            }
            forced = true;
        }
        let mut hold_until: Option<std::time::Instant> = None;
        loop {
            tokio::select! {
                biased;
                _ = stop.changed() => return,
                _ = interval.tick() => {}
            }
            if hold_until.is_some_and(|until| std::time::Instant::now() < until) {
                continue;
            }
            let now = OffsetDateTime::now_utc();
            let local = jakarta(now);
            let (date, queue_age_s) = if std::mem::take(&mut forced) {
                (Some(date_text(local.date())), 0)
            } else {
                let age = u32::from(local.hour().saturating_sub(BACKUP_HOUR)) * 3600
                    + u32::from(local.minute()) * 60
                    + u32::from(local.second());
                (due(&dirs, now), age)
            };
            let Some(date) = date else { continue };
            println!(
                "Maintenance due job=backup job_id={date} owner={process} pending=1 queue_age_s={queue_age_s}"
            );
            let (url, directories) = (database_url.clone(), dirs.clone());
            let now_ms = (now.unix_timestamp_nanos() / 1_000_000) as i64;
            let started = std::time::Instant::now();
            let backup_date = date.clone();
            let made = tokio::task::spawn_blocking(move || {
                make_backup(&url, &directories, &backup_date, now_ms)
            })
            .await;
            let duration_ms = started.elapsed().as_millis();
            match made {
                Ok(Ok(BackupResult::Published)) => {
                    println!(
                        "Backup made for {date} job=backup job_id={date} owner={process} pending=0 duration_ms={duration_ms}"
                    );
                    hold_until = None;
                }
                Ok(Ok(BackupResult::AlreadyComplete)) => println!(
                    "Maintenance skipped job=backup job_id={date} owner={process} status=already_complete pending=0 duration_ms={duration_ms}"
                ),
                Ok(Ok(BackupResult::Busy)) => println!(
                    "Maintenance skipped job=backup job_id={date} owner={process} status=lock_busy pending=1 duration_ms={duration_ms}"
                ),
                _ => {
                    eprintln!(
                        "Maintenance failed job=backup job_id={date} owner={process} pending=1 duration_ms={duration_ms}"
                    );
                    hold_until = Some(std::time::Instant::now() + RETRY_AFTER);
                }
            }
        }
    })
}

// ---- RPC -------------------------------------------------------------------

/// One day's backup as the Owner's Console sees it.
#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct BackupDto {
    pub date: String,
    pub dump: String,
    pub dump_sha256: String,
    #[cfg_attr(feature = "client-types", specta(type = specta_typescript::Number))]
    pub dump_size: i64,
    pub manifest: String,
    #[cfg_attr(feature = "client-types", specta(type = specta_typescript::Number))]
    pub created_at_ms: i64,
}

/// A page of the file store's files.
#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct FilesPageDto {
    pub files: Vec<StoredFile>,
    /// The `after` of the next page; none on the last one.
    pub next: Option<String>,
}

/// The backups that have both a dump and a file list, newest first.
pub fn list() -> Vec<BackupDto> {
    let Some(dirs) = dirs() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for date in dates_of(&dirs.backups, "files-", ".json") {
        let Ok(text) = fs::read(dirs.backups.join(manifest_name(&date))) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_slice::<Manifest>(&text) else {
            continue;
        };
        if !dirs.backups.join(dump_name(&date)).is_file() {
            continue;
        }
        found.push(BackupDto {
            date: date.clone(),
            dump: dump_name(&date),
            dump_sha256: manifest.dump_sha256,
            dump_size: manifest.dump_size,
            manifest: manifest_name(&date),
            created_at_ms: manifest.created_at_ms,
        });
    }
    found.reverse();
    found
}

/// The file store's files after `after` (a SHA-256), 500 at a time.
pub fn files_since(after: Option<&str>) -> Result<FilesPageDto, CommandError> {
    if let Some(after) = after
        && !is_sha256(after)
    {
        return Err(CommandError::validation(
            "after",
            Message::new("error.rpc.invalidArguments"),
        ));
    }
    let Some(dirs) = dirs() else {
        return Ok(FilesPageDto {
            files: Vec::new(),
            next: None,
        });
    };
    let all = stored_files(&dirs.files).map_err(CommandError::storage_failure)?;
    let mut page: Vec<StoredFile> = all
        .into_iter()
        .filter(|file| after.is_none_or(|after| file.sha256.as_str() > after))
        .take(PAGE + 1)
        .collect();
    let next = (page.len() > PAGE).then(|| {
        page.truncate(PAGE);
        page.last().map(|file| file.sha256.clone())
    });
    Ok(FilesPageDto {
        files: page,
        next: next.flatten(),
    })
}

// ---- routes ----------------------------------------------------------------

pub fn router(pool: Pool) -> Router {
    Router::new()
        .route("/api/v1/backups/{name}", get(download_backup))
        .route("/api/v1/files/{sha}", get(download_file))
        .with_state(pool)
}

fn owner(tx: &Tx<'_>, headers: &HeaderMap) -> Result<Actor, CommandError> {
    let actor = auth::authenticate_app(tx, headers, "", Some(auth::policy::SessionApp::Console))?;
    Access::Owner.authorize(Some(&actor))?;
    Ok(actor)
}

fn failure(error: CommandError) -> Response {
    let status = match &error {
        CommandError::Unauthorized { .. } => StatusCode::UNAUTHORIZED,
        CommandError::Forbidden { .. } => StatusCode::FORBIDDEN,
        CommandError::NotFound { .. } => StatusCode::NOT_FOUND,
        CommandError::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, Json(error)).into_response()
}

async fn download_backup(
    State(pool): State<Pool>,
    UrlPath(name): UrlPath<String>,
    headers: HeaderMap,
) -> Response {
    let early = headers.clone();
    if let Err(error) = run(&pool, move |tx| owner(tx, &early).map(drop)).await {
        return failure(error);
    }
    let Some(dirs) = dirs().filter(|_| is_backup_name(&name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    send(
        dirs.backups.join(&name),
        &headers,
        "application/octet-stream",
    )
    .await
}

async fn download_file(
    State(pool): State<Pool>,
    UrlPath(sha): UrlPath<String>,
    headers: HeaderMap,
) -> Response {
    let early = headers.clone();
    if let Err(error) = run(&pool, move |tx| owner(tx, &early).map(drop)).await {
        return failure(error);
    }
    let Some(dirs) = dirs().filter(|_| is_sha256(&sha)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let live = file_path(&dirs.files, &sha);
    let response = send(live, &headers, "application/octet-stream").await;
    if response.status() != StatusCode::NOT_FOUND {
        return response;
    }
    for date in dates_of(&dirs.backups, "files-", ".json").into_iter().rev() {
        let saved = dirs.backups.join(format!("files-{date}/{sha}.kemxtri"));
        let response = send(saved, &headers, "application/octet-stream").await;
        if response.status() != StatusCode::NOT_FOUND {
            return response;
        }
    }
    StatusCode::NOT_FOUND.into_response()
}

/// Parses `bytes=start-` or `bytes=start-end` against a file of `size`.
fn byte_range(value: &str, size: u64) -> Option<(u64, u64)> {
    let spec = value.strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    let start: u64 = start.parse().ok()?;
    let end: u64 = if end.is_empty() {
        size.checked_sub(1)?
    } else {
        end.parse::<u64>().ok()?.min(size.checked_sub(1)?)
    };
    (start <= end && start < size).then_some((start, end))
}

/// Streams the file, or the requested byte range of it.
async fn send(path: PathBuf, headers: &HeaderMap, content_type: &'static str) -> Response {
    let Ok(mut file) = tokio::fs::File::open(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !meta.is_file() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let size = meta.len();
    let mut response = Response::new(Body::empty());
    let out = response.headers_mut();
    out.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    out.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    out.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    let (start, end) = match range {
        None => (0, size.saturating_sub(1)),
        Some(value) => match byte_range(value, size) {
            Some(range) => range,
            None => {
                *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
                if let Ok(value) = HeaderValue::from_str(&format!("bytes */{size}")) {
                    response.headers_mut().insert(header::CONTENT_RANGE, value);
                }
                return response;
            }
        },
    };
    let length = if size == 0 { 0 } else { end - start + 1 };
    if range.is_some() {
        *response.status_mut() = StatusCode::PARTIAL_CONTENT;
        if let Ok(value) = HeaderValue::from_str(&format!("bytes {start}-{end}/{size}")) {
            response.headers_mut().insert(header::CONTENT_RANGE, value);
        }
    }
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    if start > 0 && file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    *response.body_mut() = Body::from_stream(ReaderStream::new(file.take(length)));
    response
}
