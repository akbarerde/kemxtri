//! Server backups and their download routes.
//!
//! Every night from 02:00 Asia/Jakarta (the first tick that finds the day's
//! backup missing makes it), `pg_dump -Fc` writes
//! `DATA_DIR/backups/kemxtri-<date>.dump` (one consistent snapshot, even
//! while people write) and, **after** the dump, `files-<date>.json`: the
//! SHA-256 and size of every file in the file store. Because the list is
//! taken after the dump, every file the dump refers to is on it (a file is
//! stored before the row that refers to it). Fourteen of each are kept.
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
use tokio_util::io::ReaderStream;

use crate::{
    auth,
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
    // A dump cut off by a stopped server is never a backup.
    if let Ok(entries) = fs::read_dir(&backups) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(".part-") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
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

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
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
fn stored_files(files: &Path) -> Vec<StoredFile> {
    let mut found = Vec::new();
    if let Ok(entries) = fs::read_dir(files.join("bundles")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(sha) = name.strip_suffix(".kemxtri") else {
                continue;
            };
            if !is_sha256(sha) {
                continue;
            }
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
            {
                found.push(StoredFile {
                    sha256: sha.to_owned(),
                    size: meta.len() as i64,
                });
            }
        }
    }
    found.sort_by(|a, b| a.sha256.cmp(&b.sha256));
    found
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

fn pg_environment(database_url: &str) -> Result<Vec<(&'static str, String)>, String> {
    let url = url::Url::parse(database_url).map_err(|_| "DATABASE_URL is not a URL".to_owned())?;
    let decode = |value: &str| {
        let bytes = value.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut index = 0;
        while index < bytes.len() {
            let hex = bytes
                .get(index + 1..index + 3)
                .and_then(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok());
            match (bytes[index], hex) {
                (b'%', Some(byte)) => {
                    out.push(byte);
                    index += 3;
                }
                (byte, _) => {
                    out.push(byte);
                    index += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    let mut environment = vec![
        ("PGHOST", url.host_str().unwrap_or("localhost").to_owned()),
        ("PGPORT", url.port().unwrap_or(5432).to_string()),
        ("PGUSER", decode(url.username())),
        ("PGDATABASE", url.path().trim_start_matches('/').to_owned()),
    ];
    if let Some(password) = url.password() {
        environment.push(("PGPASSWORD", decode(password)));
    }
    Ok(environment)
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

/// Writes the day's dump and file list, then drops the oldest beyond
/// [`KEPT`].
fn make_backup(database_url: &str, dirs: &Dirs, date: &str, now_ms: i64) -> Result<(), String> {
    let environment = pg_environment(database_url)?;
    let part = dirs.backups.join(format!(".part-{}", dump_name(date)));
    let target = dirs.backups.join(dump_name(date));
    let program = std::env::var("PG_DUMP").unwrap_or_else(|_| "pg_dump".to_owned());
    let output = Command::new(&program)
        .args(["--format=custom", "--no-owner", "--file"])
        .arg(&part)
        .envs(environment)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "pg_dump failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    fs::rename(&part, &target).map_err(|error| error.to_string())?;
    let (dump_sha256, dump_size) = sha256_of(&target).map_err(|error| error.to_string())?;

    // After the dump: every file it refers to exists by now.
    let manifest = Manifest {
        created_at_ms: now_ms,
        dump: dump_name(date),
        dump_sha256,
        dump_size: dump_size as i64,
        files: stored_files(&dirs.files),
    };
    let part = dirs.backups.join(format!(".part-{}", manifest_name(date)));
    fs::write(
        &part,
        serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    fs::rename(&part, dirs.backups.join(manifest_name(date))).map_err(|error| error.to_string())?;
    prune(&dirs.backups);
    Ok(())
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
    for (prefix, suffix) in [("kemxtri-", ".dump"), ("files-", ".json")] {
        let dates = dates_of(backups, prefix, suffix);
        if dates.len() > KEPT {
            for date in &dates[..dates.len() - KEPT] {
                let _ = fs::remove_file(backups.join(format!("{prefix}{date}{suffix}")));
            }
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
pub fn spawn_job(config: &Config) -> tokio::task::JoinHandle<()> {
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
            tokio::time::sleep(Duration::from_secs(seconds)).await;
            forced = true;
        }
        let mut hold_until: Option<std::time::Instant> = None;
        loop {
            interval.tick().await;
            if hold_until.is_some_and(|until| std::time::Instant::now() < until) {
                continue;
            }
            let now = OffsetDateTime::now_utc();
            let date = if forced {
                forced = false;
                Some(date_text(jakarta(now).date()))
            } else {
                due(&dirs, now)
            };
            let Some(date) = date else { continue };
            let (url, directories) = (database_url.clone(), dirs.clone());
            let now_ms = (now.unix_timestamp_nanos() / 1_000_000) as i64;
            let made = tokio::task::spawn_blocking(move || {
                make_backup(&url, &directories, &date, now_ms).map(|()| date)
            })
            .await;
            match made {
                Ok(Ok(date)) => {
                    println!("Backup made for {date}");
                    hold_until = None;
                }
                Ok(Err(error)) => {
                    eprintln!("Backup failed: {error}");
                    hold_until = Some(std::time::Instant::now() + RETRY_AFTER);
                }
                Err(error) => {
                    eprintln!("Backup failed: {error}");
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
    let all = stored_files(&dirs.files);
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
    let actor = auth::authenticate(tx, headers, "")?;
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
    send(
        file_path(&dirs.files, &sha),
        &headers,
        "application/octet-stream",
    )
    .await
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
