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
    collections::BTreeMap,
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
use kemxtri_kernel::{
    backup_retention,
    clock::{Clock, SystemClock},
    message::Message,
};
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
fn backup_date(name: &str) -> Option<&str> {
    let date = name
        .strip_prefix("kemxtri-")
        .and_then(|rest| rest.strip_suffix(".dump"))
        .or_else(|| {
            name.strip_prefix("files-")
                .and_then(|rest| rest.strip_suffix(".json"))
        })?;
    (date.len() == 10
        && date.bytes().enumerate().all(|(index, byte)| {
            if index == 4 || index == 7 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        }))
    .then_some(date)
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
    created_at_ms: Option<i64>,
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
    Idle,
    Published,
    AlreadyComplete,
    Busy,
}

/// Retires expired sets under the same lock used to publish new ones.
fn backup_tick(
    database_url: &str,
    dirs: &Dirs,
    date: Option<&str>,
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
    if !locked {
        return Ok(BackupResult::Busy);
    }

    fs::create_dir_all(&dirs.backups)?;
    if recover_pending_manifests(&dirs.backups).is_err() {
        eprintln!("Maintenance failed job=backup_staging");
    }
    if prune(&dirs.backups, now_ms).is_err() {
        eprintln!("Maintenance failed job=backup_expiry");
    }
    let Some(date) = date else {
        return Ok(BackupResult::Idle);
    };
    let manifest_path = dirs.backups.join(manifest_name(date));
    let dump_path = dirs.backups.join(dump_name(date));
    if dump_path.is_file() && manifest_path.is_file() {
        return Ok(BackupResult::AlreadyComplete);
    }
    if retired_manifest(&dirs.backups, date).try_exists()? {
        return Err("Retired backup cleanup is pending".into());
    }
    if manifest_path.try_exists()? {
        let manifest = read_manifest(&manifest_path, date).ok_or("Invalid published manifest")?;
        remove_backup_components(&dirs.backups, date, &manifest)?;
        fs::remove_file(&manifest_path)?;
    }
    let pending = manifest_path.with_extension("json.part");
    if pending.try_exists()? {
        let manifest = read_manifest(&pending, date).ok_or("Invalid pending backup manifest")?;
        if complete_pending_components(&dirs.backups, date, &manifest)? {
            fs::rename(pending, manifest_path)?;
            tx.commit()?;
            return Ok(BackupResult::Published);
        }
        remove_backup_components(&dirs.backups, date, &manifest)?;
        fs::remove_file(&pending)?;
    }
    let staging = tempfile::Builder::new()
        .prefix(&format!(".part-backup-{date}-"))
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
        created_at_ms: Some(now_ms),
        dump: dump_name(date),
        dump_sha256,
        dump_size: dump_size as i64,
        files,
    };
    let json = staging.path().join(manifest_name(date));
    let manifest_tmp = json.with_extension("json.tmp");
    let file = fs::File::create(&manifest_tmp)?;
    serde_json::to_writer_pretty(&file, &manifest)?;
    file.sync_all()?;
    drop(file);
    fs::rename(manifest_tmp, &json)?;

    // Once there is a complete set, leave it recoverable even if a rename
    // returns an error and this function exits normally.
    let staging = staging.keep();
    fs::rename(json, &pending)?;
    if !complete_pending_components(&dirs.backups, date, &manifest)? {
        return Err("Complete staged backup could not be verified".into());
    }
    fs::rename(pending, manifest_path)?;
    let _ = fs::remove_dir(staging);
    tx.commit()?;
    Ok(BackupResult::Published)
}

/// Dates that have a backup of this kind, oldest first.
fn dates_of(backups: &Path, suffix: &str) -> std::io::Result<Vec<String>> {
    let mut dates = Vec::new();
    for entry in fs::read_dir(backups)? {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if let Some(date) = name
            .strip_prefix("files-")
            .and_then(|name| name.strip_suffix(suffix))
            && backup_date(&manifest_name(date)).is_some()
        {
            dates.push(date.to_owned());
        }
    }
    dates.sort();
    Ok(dates)
}

fn read_manifest(path: &Path, date: &str) -> Option<Manifest> {
    parse_manifest(&fs::read(path).ok()?, date)
}

fn parse_manifest(bytes: &[u8], date: &str) -> Option<Manifest> {
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    (manifest.dump == dump_name(date)
        && is_sha256(&manifest.dump_sha256)
        && manifest.dump_size >= 0
        && manifest
            .files
            .iter()
            .all(|file| is_sha256(&file.sha256) && file.size >= 0))
    .then_some(manifest)
}

fn available_manifest(backups: &Path, date: &str, now_ms: i64) -> Option<Manifest> {
    let manifest = read_manifest(&backups.join(manifest_name(date)), date)?;
    (!backup_retention::expired(date, manifest.created_at_ms, now_ms)
        && backups.join(dump_name(date)).is_file())
    .then_some(manifest)
}

fn retired_manifest(backups: &Path, date: &str) -> PathBuf {
    backups
        .join(manifest_name(date))
        .with_extension("json.expired")
}

fn staging_dirs(backups: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(backups)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(".part-backup-")
            && entry.file_type()?.is_dir()
        {
            dirs.push(entry.path());
        }
    }
    Ok(dirs)
}

/// Older Workers kept the manifest in process staging until the final rename.
fn recover_pending_manifests(backups: &Path) -> std::io::Result<()> {
    for staging in staging_dirs(backups)? {
        for date in dates_of(&staging, ".json")? {
            let file = manifest_name(&date);
            let source = staging.join(&file);
            let published = backups.join(file);
            let pending = published.with_extension("json.part");
            if !published.try_exists()?
                && !pending.try_exists()?
                && !retired_manifest(backups, &date).try_exists()?
                && read_manifest(&source, &date).is_some()
            {
                fs::rename(source, pending)?;
            }
        }
    }
    Ok(())
}

fn allow_missing(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn backup_file_matches(path: &Path, sha: &str, size: i64) -> std::io::Result<bool> {
    let metadata = fs::symlink_metadata(path)?;
    Ok(metadata.is_file()
        && u64::try_from(size).ok() == Some(metadata.len())
        && sha256_of(path)?.0 == sha)
}

fn verify_retired_file(path: &Path, sha: &str, size: i64) -> std::io::Result<()> {
    if backup_file_matches(path, sha, size)? {
        Ok(())
    } else {
        Err(std::io::Error::other(
            "Retired backup component does not match its manifest",
        ))
    }
}

/// Verifies a complete unpublished generation before promoting either component.
fn complete_pending_components(
    backups: &Path,
    date: &str,
    manifest: &Manifest,
) -> std::io::Result<bool> {
    let archive = backups.join(format!("files-{date}"));
    if backups.join(manifest_name(date)).try_exists()? {
        return Ok(false);
    }
    let archive_matches = archive_is_complete(&archive, manifest);
    let name = dump_name(date);
    let canonical = backups.join(&name);
    let dump_matches = match fs::symlink_metadata(&canonical) {
        Ok(metadata) if metadata.is_file() => {
            verify_retired_file(&canonical, &manifest.dump_sha256, manifest.dump_size).is_ok()
        }
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    if archive_matches && dump_matches {
        remove_archive_marker(&archive, manifest)?;
        return Ok(true);
    }
    for staging in staging_dirs(backups)? {
        let staged = staging.join(&name);
        let staged_archive = staging.join("bundles");
        if !(dump_matches
            || verify_retired_file(&staged, &manifest.dump_sha256, manifest.dump_size).is_ok())
            || !(archive_matches || archive_is_complete(&staged_archive, manifest))
        {
            continue;
        }
        if !archive_matches {
            match fs::symlink_metadata(&archive) {
                Ok(metadata) if metadata.is_dir() => {
                    let displaced = staging.join(format!("files-{date}.displaced"));
                    if displaced.try_exists()? {
                        return Err(std::io::Error::other(
                            "Displaced backup archive already exists",
                        ));
                    }
                    fs::rename(&archive, displaced)?;
                }
                Ok(_) => return Err(std::io::Error::other("Invalid backup archive type")),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            // Ownership must travel with the directory if dump promotion fails.
            if !has_archive_marker(&staged_archive, manifest)? {
                fs::File::create_new(archive_marker(&staged_archive, manifest))?;
            }
            fs::rename(staged_archive, &archive)?;
        } else if !dump_matches && staged_archive.try_exists()? {
            // The dump is about to leave staging. Give the leftover archive
            // its own date so expiry can still find it after a restart.
            let redundant = staging.join(format!("files-{date}.redundant"));
            if !fs::symlink_metadata(&staged_archive)?.is_dir() || redundant.try_exists()? {
                return Err(std::io::Error::other("Invalid redundant backup archive"));
            }
            fs::rename(staged_archive, redundant)?;
        }
        if !dump_matches {
            fs::rename(staged, &canonical)?;
        }
        remove_archive_marker(&archive, manifest)?;
        let _ = fs::remove_dir(staging);
        return Ok(true);
    }
    Ok(false)
}

fn archive_is_complete(archive: &Path, manifest: &Manifest) -> bool {
    verified_archive_paths(archive, manifest).is_ok_and(|files| files.len() == manifest.files.len())
}

const ARCHIVE_MARKER_PREFIX: &str = ".pending-dump-";

fn archive_marker(archive: &Path, manifest: &Manifest) -> PathBuf {
    archive.join(format!("{ARCHIVE_MARKER_PREFIX}{}", manifest.dump_sha256))
}

fn has_archive_marker(archive: &Path, manifest: &Manifest) -> std::io::Result<bool> {
    match fs::symlink_metadata(archive_marker(archive, manifest)) {
        Ok(metadata) if metadata.is_file() && metadata.len() == 0 => Ok(true),
        Ok(_) => Err(std::io::Error::other("Invalid backup archive marker")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn remove_archive_marker(archive: &Path, manifest: &Manifest) -> std::io::Result<()> {
    if has_archive_marker(archive, manifest)? {
        allow_missing(fs::remove_file(archive_marker(archive, manifest)))?;
    }
    Ok(())
}

fn remove_retired(backups: &Path, date: &str, now_ms: i64) -> std::io::Result<()> {
    // A published manifest always wins over a stale retirement marker.
    if backups.join(manifest_name(date)).try_exists()? {
        return Err(std::io::Error::other("Backup is still published"));
    }
    let retired = retired_manifest(backups, date);
    let manifest = read_manifest(&retired, date)
        .filter(|manifest| backup_retention::expired(date, manifest.created_at_ms, now_ms))
        .ok_or_else(|| std::io::Error::other("Invalid retired backup manifest"))?;
    remove_backup_components(backups, date, &manifest)?;
    allow_missing(fs::remove_file(retired))
}

fn remove_backup_components(
    backups: &Path,
    date: &str,
    manifest: &Manifest,
) -> std::io::Result<()> {
    let dump_name = dump_name(date);
    remove_components(
        &backups.join(&dump_name),
        &backups.join(format!("files-{date}")),
        manifest,
    )?;
    remove_staging_components(backups, date, manifest)
}

fn remove_staging_components(
    backups: &Path,
    date: &str,
    manifest: &Manifest,
) -> std::io::Result<()> {
    let dump_name = dump_name(date);
    for staging in staging_dirs(backups)? {
        let dump = staging.join(&dump_name);
        // The basename also occurs in partial dumps and other attempts.
        // Only this generation's verified payload belongs to its marker.
        match backup_file_matches(&dump, &manifest.dump_sha256, manifest.dump_size) {
            Ok(true) => {}
            Ok(false) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        }
        // Publication moves the archive before the dump, so a staging dump
        // identifies the date of any archive that remains in that directory.
        for entry in fs::read_dir(&staging)? {
            let name = entry?.file_name();
            if name != dump_name.as_str()
                && name != "bundles"
                && name.to_str().and_then(staging_archive_date) != Some(date)
            {
                return Err(std::io::Error::other("Unknown backup staging entry"));
            }
        }
        remove_components(&dump, &staging.join("bundles"), manifest)?;
        // Dated archives have their own expiry pass.
        let _ = fs::remove_dir(staging);
    }
    Ok(())
}

fn remove_owned_pending_payload(
    backups: &Path,
    date: &str,
    manifest: &Manifest,
) -> std::io::Result<()> {
    let archive = backups.join(format!("files-{date}"));
    if has_archive_marker(&archive, manifest)? {
        remove_verified_archive(&archive, manifest)?;
    }
    remove_staging_components(backups, date, manifest)
}

fn remove_components(dump: &Path, archive: &Path, manifest: &Manifest) -> std::io::Result<()> {
    allow_missing(verify_retired_file(
        dump,
        &manifest.dump_sha256,
        manifest.dump_size,
    ))?;
    remove_verified_archive(archive, manifest)?;
    // The staged dump still supplies the archive's date if the Worker stops
    // partway through deletion.
    allow_missing(fs::remove_file(dump))
}

fn remove_verified_archive(archive: &Path, manifest: &Manifest) -> std::io::Result<()> {
    if archive.try_exists()? {
        for path in verified_archive_paths(archive, manifest)? {
            allow_missing(fs::remove_file(path))?;
        }
        remove_archive_marker(archive, manifest)?;
        allow_missing(fs::remove_dir(archive))?;
    }
    Ok(())
}

fn verified_archive_paths(archive: &Path, manifest: &Manifest) -> std::io::Result<Vec<PathBuf>> {
    if !fs::symlink_metadata(archive)?.is_dir() {
        return Err(std::io::Error::other("Invalid backup bundle directory"));
    }
    let files: BTreeMap<_, _> = manifest
        .files
        .iter()
        .map(|entry| (entry.sha256.as_str(), entry.size))
        .collect();
    let mut paths = Vec::new();
    let marker = archive_marker(archive, manifest);
    for entry in fs::read_dir(archive)? {
        let entry = entry?;
        let path = entry.path();
        if path == marker && has_archive_marker(archive, manifest)? {
            continue;
        }
        let name = entry.file_name();
        let sha = name
            .to_str()
            .and_then(|name| name.strip_suffix(".kemxtri"))
            .filter(|sha| is_sha256(sha))
            .ok_or_else(|| std::io::Error::other("Unknown backup bundle"))?;
        let size = files
            .get(sha)
            .ok_or_else(|| std::io::Error::other("Unknown backup bundle"))?;
        verify_retired_file(&path, sha, *size)?;
        paths.push(path);
    }
    Ok(paths)
}

fn staging_archive_date(name: &str) -> Option<&str> {
    let (date, suffix) = name.strip_prefix("files-")?.split_once('.')?;
    matches!(suffix, "displaced" | "redundant").then_some(date)
}

fn unpublished_staging_date(staging: &Path) -> Option<&str> {
    let name = staging
        .file_name()?
        .to_str()?
        .strip_prefix(".part-backup-")?;
    let date = name.get(..10)?;
    name.get(10..)?.strip_prefix('-')?.chars().next()?;
    Some(date)
}

fn legacy_staging_date(staging: &Path) -> std::io::Result<Option<String>> {
    let mut date = None;
    for entry in fs::read_dir(staging)? {
        let entry = entry?;
        let name = entry.file_name();
        if let Some(dump_date) = name
            .to_str()
            .filter(|name| name.ends_with(".dump"))
            .and_then(backup_date)
            && backup_retention::creation_ms(dump_date, None).is_some()
            && entry.file_type()?.is_file()
            && date.replace(dump_date.to_owned()).is_some()
        {
            return Ok(None);
        }
    }
    let manifests = dates_of(staging, ".json")?;
    Ok(date.filter(|date| manifests.iter().all(|manifest_date| manifest_date == date)))
}

fn remove_invalid_pending(marker: &Path, date: &str) -> std::io::Result<()> {
    match fs::symlink_metadata(marker) {
        Ok(metadata) if metadata.is_file() => {
            if parse_manifest(&fs::read(marker)?, date).is_none() {
                allow_missing(fs::remove_file(marker))?;
            }
            Ok(())
        }
        Ok(_) => Err(std::io::Error::other("Invalid pending manifest type")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn remove_unpublished_staging(backups: &Path, staging: &Path, date: &str) -> std::io::Result<()> {
    let manifest = manifest_name(date);
    if cleanup_has_manifest(backups, date)? {
        return Ok(());
    }
    let staged = staging.join(&manifest);
    match fs::symlink_metadata(&staged) {
        Ok(metadata) if metadata.is_file() => {
            if parse_manifest(&fs::read(&staged)?, date).is_some() {
                return Ok(());
            }
            allow_missing(fs::remove_file(&staged))?;
        }
        Ok(_) => return Err(std::io::Error::other("Invalid unpublished manifest type")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let temporary = staged.with_extension("json.tmp");
    match fs::symlink_metadata(&temporary) {
        Ok(metadata) if metadata.is_file() => allow_missing(fs::remove_file(temporary))?,
        Ok(_) => return Err(std::io::Error::other("Invalid unpublished manifest type")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    // A date recorded before the dump starts also covers incomplete writes.
    let dump = staging.join(dump_name(date));
    match fs::symlink_metadata(&dump) {
        Ok(metadata) if metadata.is_file() => allow_missing(fs::remove_file(dump))?,
        Ok(_) => return Err(std::io::Error::other("Invalid unpublished dump type")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let archive = staging.join("bundles");
    if archive.try_exists()? {
        if !fs::symlink_metadata(&archive)?.is_dir() {
            return Err(std::io::Error::other("Invalid unpublished archive type"));
        }
        for entry in fs::read_dir(&archive)? {
            let entry = entry?;
            let name = entry.file_name();
            if entry.file_type()?.is_file()
                && name.to_str().is_some_and(|name| {
                    name.strip_suffix(".kemxtri").is_some_and(is_sha256)
                        || is_empty_archive_marker(name, &entry.path())
                })
            {
                allow_missing(fs::remove_file(entry.path()))?;
            }
        }
        allow_missing(fs::remove_dir(archive))?;
    }
    Ok(())
}

fn cleanup_has_manifest(backups: &Path, date: &str) -> std::io::Result<bool> {
    Ok(backups
        .join(manifest_name(date))
        .with_extension("json.part")
        .try_exists()?
        || retired_manifest(backups, date).try_exists()?)
}

fn remove_dated_staging_archive(archive: &Path) -> std::io::Result<()> {
    if !fs::symlink_metadata(archive)?.is_dir() {
        return Err(std::io::Error::other("Invalid dated staging archive type"));
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(archive)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name
            .to_str()
            .is_some_and(|name| is_empty_archive_marker(name, &path))
        {
            paths.push(path);
            continue;
        }
        let sha = name
            .to_str()
            .and_then(|name| name.strip_suffix(".kemxtri"))
            .filter(|sha| is_sha256(sha))
            .ok_or_else(|| std::io::Error::other("Unknown dated staging bundle"))?;
        if !entry.file_type()?.is_file() || sha256_of(&path)?.0 != sha {
            return Err(std::io::Error::other("Unverified dated staging bundle"));
        }
        paths.push(path);
    }
    for path in paths {
        allow_missing(fs::remove_file(path))?;
    }
    allow_missing(fs::remove_dir(archive))
}

fn is_empty_archive_marker(name: &str, path: &Path) -> bool {
    name.strip_prefix(ARCHIVE_MARKER_PREFIX)
        .is_some_and(is_sha256)
        && fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == 0)
}

fn prune(backups: &Path, now_ms: i64) -> std::io::Result<()> {
    let mut result = Ok(());
    for suffix in [".json", ".json.part"] {
        for date in dates_of(backups, suffix)? {
            if !backup_retention::date_may_be_expired(&date, now_ms) {
                continue;
            }
            let marker = backups.join(format!("files-{date}{suffix}"));
            let Some(manifest) = read_manifest(&marker, &date) else {
                if suffix == ".json.part"
                    && backup_retention::expired(&date, None, now_ms)
                    && let Err(error) = remove_invalid_pending(&marker, &date)
                {
                    result = Err(error);
                }
                continue;
            };
            if suffix == ".json.part" && backups.join(manifest_name(&date)).try_exists()? {
                continue;
            }
            if backup_retention::expired(&date, manifest.created_at_ms, now_ms) {
                // Hide the set and leave enough state to resume deletion.
                let retired = retired_manifest(backups, &date);
                if retired.try_exists()? {
                    result = Err(std::io::Error::other(
                        "Duplicate publication and retirement markers",
                    ));
                    continue;
                }
                if suffix == ".json.part" {
                    let canonical = backups.join(dump_name(&date));
                    let canonical_match = match backup_file_matches(
                        &canonical,
                        &manifest.dump_sha256,
                        manifest.dump_size,
                    ) {
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => backups
                            .join(format!("files-{date}"))
                            .try_exists()
                            .map(|exists| !exists),
                        result => result,
                    };
                    let retire_as_set = match canonical_match {
                        Ok(verified) => verified,
                        Err(error) => {
                            result = Err(error);
                            continue;
                        }
                    };
                    if !retire_as_set {
                        // An unrelated canonical dump or archive must not
                        // prevent retirement of data the pending marker owns.
                        if backup_retention::expired(&date, None, now_ms)
                            && let Err(error) =
                                remove_owned_pending_payload(backups, &date, &manifest)
                                    .and_then(|()| allow_missing(fs::remove_file(&marker)))
                        {
                            result = Err(error);
                        }
                        continue;
                    }
                }
                if let Err(error) = fs::rename(marker, retired) {
                    result = Err(error);
                }
            }
        }
    }
    for date in dates_of(backups, ".json.expired")? {
        if let Err(error) = remove_retired(backups, &date, now_ms) {
            result = Err(error);
        }
    }
    for mut staging in staging_dirs(backups)? {
        for entry in fs::read_dir(&staging)? {
            let entry = entry?;
            let name = entry.file_name();
            if let Some(date) = name.to_str().and_then(staging_archive_date)
                && backup_retention::expired(date, None, now_ms)
                && let Err(error) = remove_dated_staging_archive(&entry.path())
            {
                result = Err(error);
            }
        }
        let mut date = unpublished_staging_date(&staging).map(str::to_owned);
        if date.is_none()
            && let Some(legacy_date) = legacy_staging_date(&staging)?
            && backup_retention::expired(&legacy_date, None, now_ms)
            && !cleanup_has_manifest(backups, &legacy_date)?
        {
            // Record the date in the directory before removing either item
            // that proves it, so a partial cleanup can still be retried.
            let legacy_name = staging
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let renamed = backups.join(format!(".part-backup-{legacy_date}-{legacy_name}"));
            let renamed_result = if renamed.try_exists()? {
                Err(std::io::Error::other(
                    "Dated staging directory already exists",
                ))
            } else {
                fs::rename(&staging, &renamed)
            };
            if let Err(error) = renamed_result {
                result = Err(error);
                continue;
            }
            staging = renamed;
            date = Some(legacy_date);
        }
        if let Some(date) = date.as_deref()
            && backup_retention::expired(date, None, now_ms)
            && let Err(error) = remove_unpublished_staging(backups, &staging, date)
        {
            result = Err(error);
        }
        let _ = fs::remove_dir(staging);
    }
    result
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
            let now = OffsetDateTime::now_utc();
            let local = jakarta(now);
            let (date, queue_age_s) = if std::mem::take(&mut forced) {
                (Some(date_text(local.date())), 0)
            } else if hold_until.is_some_and(|until| std::time::Instant::now() < until) {
                (None, 0)
            } else {
                let age = u32::from(local.hour().saturating_sub(BACKUP_HOUR)) * 3600
                    + u32::from(local.minute()) * 60
                    + u32::from(local.second());
                (due(&dirs, now), age)
            };
            if let Some(date) = &date {
                println!(
                    "Maintenance due job=backup job_id={date} owner={process} pending=1 queue_age_s={queue_age_s}"
                );
            }
            let (url, directories) = (database_url.clone(), dirs.clone());
            let now_ms = (now.unix_timestamp_nanos() / 1_000_000) as i64;
            let started = std::time::Instant::now();
            let backup_date = date.clone();
            let made = tokio::task::spawn_blocking(move || {
                backup_tick(&url, &directories, backup_date.as_deref(), now_ms)
            })
            .await;
            let duration_ms = started.elapsed().as_millis();
            let Some(date) = date else {
                if !matches!(made, Ok(Ok(_))) {
                    eprintln!("Maintenance failed job=backup_expiry owner={process}");
                }
                continue;
            };
            match made {
                Ok(Ok(BackupResult::Idle)) => (),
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
    /// Changes when any of the sorted file references changes.
    #[cfg_attr(feature = "client-types", specta(optional))]
    pub inventory_sha256: Option<String>,
}

/// The backups that have both a dump and a file list, newest first.
pub fn list() -> Vec<BackupDto> {
    let Some(dirs) = dirs() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let now_ms = SystemClock.now_unix_ms();
    for date in dates_of(&dirs.backups, ".json").unwrap_or_default() {
        let Some(manifest) = available_manifest(&dirs.backups, &date, now_ms) else {
            continue;
        };
        found.push(BackupDto {
            date: date.clone(),
            dump: dump_name(&date),
            dump_sha256: manifest.dump_sha256,
            dump_size: manifest.dump_size,
            manifest: manifest_name(&date),
            created_at_ms: backup_retention::creation_ms(&date, manifest.created_at_ms)
                .unwrap_or(0),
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
            inventory_sha256: None,
        });
    };
    let all = stored_files(&dirs.files).map_err(CommandError::storage_failure)?;
    let mut hash = Sha256::new();
    for file in &all {
        hash.update(file.sha256.as_bytes());
        hash.update(file.size.to_be_bytes());
    }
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
        inventory_sha256: Some(hex::encode(hash.finalize())),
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
    let (Some(dirs), Some(date)) = (dirs(), backup_date(&name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if available_manifest(&dirs.backups, date, SystemClock.now_unix_ms()).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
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
    let now_ms = SystemClock.now_unix_ms();
    for date in dates_of(&dirs.backups, ".json")
        .unwrap_or_default()
        .into_iter()
        .rev()
    {
        let saved = dirs.backups.join(format!("files-{date}/{sha}.kemxtri"));
        if !saved.is_file() || available_manifest(&dirs.backups, &date, now_ms).is_none() {
            continue;
        }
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

#[cfg(test)]
mod retention_tests {
    use super::*;

    const HALF_DAY_MS: i64 = 12 * 60 * 60 * 1_000;

    fn write_set(dir: &Path, date: &str, exact_time: bool) {
        let dump = dump_name(date);
        let mut manifest = serde_json::json!({
            "dump": dump,
            "dumpSha256": hex::encode(Sha256::digest(b"d")),
            "dumpSize": 1,
            "files": [],
        });
        if exact_time {
            manifest["createdAtMs"] =
                (backup_retention::creation_ms(date, None).unwrap() - HALF_DAY_MS).into();
        }
        fs::write(dir.join(manifest_name(date)), manifest.to_string()).unwrap();
        fs::write(dir.join(dump_name(date)), b"d").unwrap();
        fs::create_dir(dir.join(format!("files-{date}"))).unwrap();
    }

    #[test]
    fn cleanup_uses_creation_time_and_keeps_legacy_restore_sets() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap() - HALF_DAY_MS;
        for date in ["2026-06-01", "2026-06-02", "2026-06-03"] {
            write_set(dir, date, true);
        }
        write_set(dir, "2026-05-31", false);
        write_set(dir, "2026-06-04", false);
        let legacy = dir.join(manifest_name("2026-06-04"));
        let bytes = fs::read(&legacy).unwrap();
        assert!(available_manifest(dir, "2026-06-02", now - 1).is_some());
        assert!(available_manifest(dir, "2026-06-02", now).is_none());

        prune(dir, now).unwrap();
        assert_eq!(
            dates_of(dir, ".json").unwrap(),
            ["2026-06-03", "2026-06-04"]
        );
        assert!(dates_of(dir, ".json.expired").unwrap().is_empty());
        assert!(!dir.join(dump_name("2026-06-02")).exists());
        assert!(!dir.join("files-2026-06-02").exists());
        assert!(available_manifest(dir, "2026-06-04", now).is_some());
        assert_eq!(fs::read(legacy).unwrap(), bytes);
    }

    #[test]
    fn hidden_set_retries_removal_after_a_partial_cleanup() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let dump = dir.join(dump_name(date));
        fs::remove_file(&dump).unwrap();
        fs::create_dir(&dump).unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert!(prune(dir, now).is_err());
        assert!(available_manifest(dir, date, now).is_none());
        assert!(retired_manifest(dir, date).is_file());

        fs::remove_dir(dump).unwrap();
        prune(dir, now).unwrap();
        prune(dir, now).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn retirement_marker_cannot_remove_a_replaced_dump() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        fs::rename(dir.join(manifest_name(date)), retired_manifest(dir, date)).unwrap();
        let dump = dir.join(dump_name(date));
        fs::write(&dump, b"x").unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert!(prune(dir, now).is_err());
        assert_eq!(fs::read(&dump).unwrap(), b"x");
        assert!(dir.join("files-2026-06-01").is_dir());

        fs::write(&dump, b"d").unwrap();
        let before_expiry = backup_retention::creation_ms(date, None).unwrap();
        assert!(prune(dir, before_expiry).is_err());
        assert!(dump.is_file());
        prune(dir, now).unwrap();
        assert!(!dump.exists());
    }

    #[test]
    fn expires_a_legacy_set_interrupted_before_publication() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let interrupted = dir.join(".part-backup-fixture");
        fs::create_dir(&interrupted).unwrap();
        let public = dir.join(manifest_name(date));
        fs::rename(&public, interrupted.join(manifest_name(date))).unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert!(available_manifest(dir, date, now).is_none());
        recover_pending_manifests(dir).unwrap();
        prune(dir, now).unwrap();
        assert!(!dir.join(dump_name(date)).exists());
        assert!(!retired_manifest(dir, date).exists());
        assert!(!interrupted.exists());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn retries_expiry_with_the_dump_and_archive_still_in_staging() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let staging = dir.join(".part-backup-fixture");
        fs::create_dir(&staging).unwrap();
        let public = dir.join(manifest_name(date));
        fs::rename(&public, public.with_extension("json.part")).unwrap();
        let dump = staging.join(dump_name(date));
        fs::rename(dir.join(dump_name(date)), &dump).unwrap();
        let archive = staging.join("bundles");
        fs::rename(dir.join(format!("files-{date}")), &archive).unwrap();
        let blocked = archive.join("unknown");
        fs::write(&blocked, b"synthetic").unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert!(prune(dir, now).is_err());
        assert!(retired_manifest(dir, date).is_file());
        assert!(blocked.is_file() && dump.is_file());
        fs::remove_file(blocked).unwrap();
        prune(dir, now).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn completes_a_verified_pending_generation_over_an_unpublished_legacy_dump() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let staging = dir.join(".part-backup-fixture");
        fs::create_dir(&staging).unwrap();
        let published = dir.join(manifest_name(date));
        let pending = published.with_extension("json.part");
        let canonical = dir.join(dump_name(date));
        let staged = staging.join(dump_name(date));
        fs::rename(&published, staging.join(manifest_name(date))).unwrap();
        fs::rename(&canonical, &staged).unwrap();
        fs::write(&canonical, b"a").unwrap();
        recover_pending_manifests(dir).unwrap();
        let manifest = read_manifest(&pending, date).unwrap();

        let conservative_cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();
        prune(dir, conservative_cutoff - 1).unwrap();
        assert!(staged.is_file() && pending.is_file());
        assert_eq!(fs::read(&canonical).unwrap(), b"a");

        let unknown = dir.join(format!("files-{date}")).join("unknown");
        fs::write(&unknown, b"fixture").unwrap();
        assert!(!complete_pending_components(dir, date, &manifest).unwrap());
        assert!(remove_backup_components(dir, date, &manifest).is_err());
        assert!(staged.is_file() && pending.is_file());
        assert_eq!(fs::read(&canonical).unwrap(), b"a");
        fs::remove_file(unknown).unwrap();

        assert!(complete_pending_components(dir, date, &manifest).unwrap());
        assert!(!staged.exists());
        assert_eq!(fs::read(&canonical).unwrap(), b"d");
        assert!(complete_pending_components(dir, date, &manifest).unwrap());
        fs::rename(pending, published).unwrap();
        assert!(available_manifest(dir, date, manifest.created_at_ms.unwrap()).is_some());
    }

    #[test]
    fn recovers_before_archive_rename_and_retires_the_displaced_archive_by_date() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let staging = dir.join(".part-backup-fixture");
        fs::create_dir(&staging).unwrap();
        let published = dir.join(manifest_name(date));
        let pending = published.with_extension("json.part");
        let canonical = dir.join(dump_name(date));
        let archive = dir.join(format!("files-{date}"));
        fs::rename(&published, &pending).unwrap();
        fs::rename(&canonical, staging.join(dump_name(date))).unwrap();
        fs::rename(&archive, staging.join("bundles")).unwrap();
        fs::write(&canonical, b"a").unwrap();
        let previous = b"a bundle from the interrupted earlier generation";
        let sha = hex::encode(Sha256::digest(previous));
        let name = format!("{sha}.kemxtri");
        fs::create_dir(&archive).unwrap();
        fs::write(archive.join(&name), previous).unwrap();
        let manifest = read_manifest(&pending, date).unwrap();

        assert!(complete_pending_components(dir, date, &manifest).unwrap());
        let displaced = staging.join(format!("files-{date}.displaced"));
        assert_eq!(fs::read(displaced.join(name)).unwrap(), previous);
        assert_eq!(fs::read(&canonical).unwrap(), b"d");
        assert!(complete_pending_components(dir, date, &manifest).unwrap());
        fs::rename(pending, published).unwrap();

        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();
        prune(dir, cutoff - 1).unwrap();
        assert!(displaced.is_dir());
        prune(dir, cutoff).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn expires_published_backup_beside_an_unrelated_partial_dump_for_the_same_date() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let staging = dir.join(".part-backup-partial");
        fs::create_dir(&staging).unwrap();
        let partial = staging.join(dump_name(date));
        fs::write(&partial, b"x").unwrap();
        let foreign = staging.join("unknown");
        fs::write(&foreign, b"unrelated fixture").unwrap();

        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();
        prune(dir, now).unwrap();
        prune(dir, now).unwrap();
        assert!(!dir.join(manifest_name(date)).exists());
        assert!(!dir.join(dump_name(date)).exists());
        assert!(!dir.join(format!("files-{date}")).exists());
        assert!(!retired_manifest(dir, date).exists());
        let dated = dir.join(format!(".part-backup-{date}-.part-backup-partial"));
        assert!(!staging.exists() && !dated.join(dump_name(date)).exists());
        assert_eq!(
            fs::read(dated.join("unknown")).unwrap(),
            b"unrelated fixture"
        );
    }

    #[test]
    fn dates_a_redundant_archive_before_promoting_the_staging_dump() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let published = dir.join(manifest_name(date));
        let pending = published.with_extension("json.part");
        fs::rename(&published, &pending).unwrap();
        let staging = dir.join(".part-backup-redundant");
        fs::create_dir(&staging).unwrap();
        let canonical = dir.join(dump_name(date));
        fs::rename(&canonical, staging.join(dump_name(date))).unwrap();
        let staged_archive = staging.join("bundles");
        fs::create_dir(&staged_archive).unwrap();
        let bundle = b"archived fixture";
        let sha = hex::encode(Sha256::digest(bundle));
        let name = format!("{sha}.kemxtri");
        for archive in [dir.join(format!("files-{date}")), staged_archive.clone()] {
            fs::write(archive.join(&name), bundle).unwrap();
        }
        let mut manifest = read_manifest(&pending, date).unwrap();
        manifest.files.push(StoredFile {
            sha256: sha,
            size: bundle.len() as i64,
        });
        fs::write(&pending, serde_json::to_vec(&manifest).unwrap()).unwrap();

        assert!(complete_pending_components(dir, date, &manifest).unwrap());
        let redundant = staging.join(format!("files-{date}.redundant"));
        assert!(!staged_archive.exists());
        assert_eq!(fs::read(redundant.join(name)).unwrap(), bundle);
        assert!(canonical.is_file());
        fs::rename(pending, published).unwrap();

        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();
        prune(dir, cutoff - 1).unwrap();
        assert!(!canonical.exists());
        assert!(redundant.is_dir());
        prune(dir, cutoff).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn expires_dated_staging_even_if_publication_never_wrote_a_manifest() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let stage = dir.join(format!(".part-backup-{date}-fixture"));
        let archive = stage.join("bundles");
        fs::create_dir_all(&archive).unwrap();
        let partial = archive.join(format!("{}.kemxtri", "a".repeat(64)));
        fs::write(&partial, b"interrupted bundle copy").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        prune(dir, cutoff - 1).unwrap();
        assert!(partial.is_file());
        prune(dir, cutoff).unwrap();
        assert!(!stage.exists());

        fs::create_dir_all(&archive).unwrap();
        fs::write(&partial, b"interrupted bundle copy").unwrap();
        let dump = stage.join(dump_name(date));
        fs::write(&dump, b"interrupted dump").unwrap();
        let manifest = stage.join(manifest_name(date));
        let temporary = manifest.with_extension("json.tmp");
        fs::write(&manifest, b"{").unwrap();
        fs::write(&temporary, b"{").unwrap();
        let foreign = stage.join("unknown");
        fs::write(&foreign, b"unrelated fixture").unwrap();
        let pending = dir.join(manifest_name(date)).with_extension("json.part");
        fs::write(&pending, b"{").unwrap();
        prune(dir, cutoff - 1).unwrap();
        assert!(pending.is_file());
        assert!(partial.is_file() && dump.is_file() && manifest.is_file());
        prune(dir, cutoff).unwrap();
        assert!(!pending.exists());
        assert!(!partial.exists() && !dump.exists());
        assert!(!manifest.exists() && !temporary.exists());
        assert!(foreign.is_file());
    }

    #[test]
    fn expires_a_legacy_truncated_manifest_without_touching_unverified_canonical_payload() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let stage = dir.join(".part-backup-legacy-fixture");
        let archive = stage.join("bundles");
        fs::create_dir_all(&archive).unwrap();
        fs::write(archive.join(format!("{}.kemxtri", "a".repeat(64))), b"copy").unwrap();
        let dump = dump_name(date);
        fs::write(stage.join(&dump), b"interrupted staged dump").unwrap();
        fs::write(stage.join(manifest_name(date)), b"{").unwrap();
        let pending = dir.join(manifest_name(date)).with_extension("json.part");
        fs::write(&pending, b"{").unwrap();
        let canonical = dir.join(&dump);
        fs::write(&canonical, b"unverified canonical dump").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        prune(dir, cutoff - 1).unwrap();
        assert!(stage.is_dir() && pending.is_file());
        prune(dir, cutoff).unwrap();
        assert!(!stage.exists() && !pending.exists());
        assert_eq!(fs::read(&canonical).unwrap(), b"unverified canonical dump");
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
    }

    #[test]
    fn retries_expired_staging_beside_an_unverified_canonical_dump() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let staging = dir.join(".part-backup-fixture");
        fs::create_dir(&staging).unwrap();
        let published = dir.join(manifest_name(date));
        let pending = published.with_extension("json.part");
        fs::rename(published, &pending).unwrap();
        let dump = dir.join(dump_name(date));
        let staged = staging.join(dump_name(date));
        fs::rename(&dump, &staged).unwrap();
        fs::write(&dump, b"another generation").unwrap();
        let archive = staging.join("bundles");
        fs::rename(dir.join(format!("files-{date}")), &archive).unwrap();
        let blocked = archive.join("unknown");
        fs::write(&blocked, b"synthetic").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        assert!(prune(dir, cutoff).is_err());
        assert!(pending.is_file() && staged.is_file());
        fs::remove_file(blocked).unwrap();
        prune(dir, cutoff).unwrap();
        assert!(!pending.exists() && !staging.exists());
        assert_eq!(fs::read(dump).unwrap(), b"another generation");
    }

    #[test]
    fn retires_a_promoted_pending_archive_beside_an_unverified_canonical_dump() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let published = dir.join(manifest_name(date));
        let pending = published.with_extension("json.part");
        fs::rename(published, &pending).unwrap();
        let archive = dir.join(format!("files-{date}"));
        let staging = dir.join(".part-backup-fixture");
        fs::create_dir(&staging).unwrap();
        let dump = dir.join(dump_name(date));
        let staged = staging.join(dump_name(date));
        fs::rename(&dump, &staged).unwrap();
        fs::write(&dump, b"unverified canonical dump").unwrap();
        let bundle = b"expired pending bundle";
        let sha = hex::encode(Sha256::digest(bundle));
        let mut manifest = read_manifest(&pending, date).unwrap();
        manifest.files.push(StoredFile {
            sha256: sha.clone(),
            size: bundle.len() as i64,
        });
        fs::write(archive.join(format!("{sha}.kemxtri")), bundle).unwrap();
        fs::write(&pending, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let owner = archive_marker(&archive, &manifest);
        fs::File::create_new(&owner).unwrap();
        let blocked = archive.join("unknown");
        fs::write(&blocked, b"keep until blocker is removed").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        assert!(prune(dir, cutoff).is_err());
        assert!(pending.is_file() && staged.is_file() && owner.is_file());
        fs::remove_file(blocked).unwrap();
        prune(dir, cutoff).unwrap();
        assert!(!pending.exists() && !staging.exists() && !archive.exists());
        assert_eq!(fs::read(dump).unwrap(), b"unverified canonical dump");
    }

    #[test]
    fn retires_verified_staging_when_only_an_unrelated_canonical_archive_exists() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let published = dir.join(manifest_name(date));
        let pending = published.with_extension("json.part");
        fs::rename(published, &pending).unwrap();
        let staging = dir.join(".part-backup-fixture");
        let archive = staging.join("bundles");
        fs::create_dir_all(&archive).unwrap();
        let dump = dir.join(dump_name(date));
        let staged = staging.join(dump_name(date));
        fs::rename(dump, &staged).unwrap();
        let blocked = archive.join("unknown");
        fs::write(&blocked, b"synthetic blocker").unwrap();
        let unrelated = dir.join(format!("files-{date}")).join("unrelated");
        fs::write(&unrelated, b"unrelated canonical archive").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        assert!(prune(dir, cutoff).is_err());
        assert!(pending.is_file() && staged.is_file());
        assert!(!retired_manifest(dir, date).exists());
        fs::remove_file(blocked).unwrap();
        prune(dir, cutoff).unwrap();
        assert!(!pending.exists() && !staging.exists());
        assert_eq!(fs::read(unrelated).unwrap(), b"unrelated canonical archive");
    }

    #[test]
    fn expires_a_backup_with_a_conflicting_timestamp_at_the_date_cutoff() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        write_set(dir, date, true);
        let path = dir.join(manifest_name(date));
        let mut manifest = read_manifest(&path, date).unwrap();
        manifest.created_at_ms = backup_retention::creation_ms("2026-07-01", None);
        fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();
        assert!(available_manifest(dir, date, cutoff - 1).is_some());
        assert!(available_manifest(dir, date, cutoff).is_none());
        prune(dir, cutoff).unwrap();
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }
}
