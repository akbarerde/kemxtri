//! Backups: the database and the artwork files in one `.zip`, made once a
//! day at startup and on demand, and restored in place.
//!
//! A backup holds `backup.json` (app, version, time, schema per module),
//! `kemxtri.db` (an online-backup snapshot, consistent while the app runs)
//! and `assets/<sha256>.<ext>`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use kemxtri_artwork::{ArtworkKindDto, Artworks};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_kernel::message::Message;
use kemxtri_projects::Projects;
use rusqlite::{Connection, MAIN_DB, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::db::{DbError, all_migrations, applied_migrations, ensure_not_newer, migrate};
use crate::error::CommandError;
use crate::startup;
use crate::state::AppState;
use crate::workflows::cascade;

const APP_NAME: &str = "KEMXTRI Console";
const BACKUP_FOLDER: &str = "backups";
/// Automatic daily backups kept; older ones are deleted.
pub const KEEP_AUTOMATIC: usize = 14;
const MANIFEST: &str = "backup.json";
const DB_ENTRY: &str = "kemxtri.db";
const ASSETS_PREFIX: &str = "assets/";
const AUTOMATIC_PREFIX: &str = "KEMXTRI backup ";
const TEMP_PREFIX: &str = "tmp-backup-";

/// The most an extracted database may take: more is not a real file.
pub(crate) const MAX_DB_BYTES: u64 = 4 << 30;
/// The most one extracted artwork file may take (imports allow 5 MB).
pub(crate) const MAX_ASSET_BYTES: u64 = 256 << 20;
/// The most extracted artwork entries one archive may install.
pub(crate) const MAX_ASSET_ENTRIES: usize = 10_000;
/// The most extracted artwork bytes one archive may install in total.
pub(crate) const MAX_TOTAL_ASSET_BYTES: u64 = 4 << 30;

/// One backup or restore at a time.
static BUSY: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    app: String,
    version: String,
    created_at_ms: i64,
    schema: BTreeMap<String, u32>,
}

/// A backup file.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileDto {
    pub path: String,
    /// When it was written (Unix ms).
    pub created_at_ms: f64,
    pub size_bytes: f64,
    /// Whether the file is a KEMXTRI backup (by its manifest).
    #[serde(skip)]
    pub is_backup: bool,
}

/// Where the data and its backups live, and the newest backup.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfoDto {
    pub data_dir: String,
    pub backup_dir: String,
    /// The newest KEMXTRI backup in the backup folder.
    pub latest: Option<BackupFileDto>,
    /// Automatic daily backups in the folder (at most 14 are kept).
    pub automatic_count: u32,
}

/// What a backup holds, read before restoring it.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummaryDto {
    /// When the backup was made (Unix ms).
    pub created_at_ms: f64,
    /// The KEMXTRI Console version that made it.
    pub version: String,
}

/// `%APPDATA%\KEMXTRI\backups`.
pub fn backup_dir(state: &AppState) -> PathBuf {
    state.data_dir.join(BACKUP_FOLDER)
}

/// The folders and the newest backup. The backup folder is created here so
/// the file dialogs can open in it before the first backup.
pub fn info(state: &AppState) -> Result<BackupInfoDto, CommandError> {
    let dir = backup_dir(state);
    let _ = fs::create_dir_all(&dir);
    let mut latest: Option<BackupFileDto> = None;
    let mut automatic_count = 0;
    for (name, path) in zip_files(&dir) {
        if is_automatic(&name) {
            automatic_count += 1;
        }
        // Other zips, and a file deleted while the folder is read, are
        // skipped.
        let Ok(file) = file_dto(&path) else {
            continue;
        };
        if !file.is_backup {
            continue;
        }
        if latest
            .as_ref()
            .is_none_or(|l| file.created_at_ms > l.created_at_ms)
        {
            latest = Some(file);
        }
    }
    Ok(BackupInfoDto {
        data_dir: state.data_dir.display().to_string(),
        backup_dir: dir.display().to_string(),
        latest,
        automatic_count,
    })
}

/// Writes a backup of the current data to `target`.
pub fn backup_now(state: &AppState, target: &Path) -> Result<BackupFileDto, CommandError> {
    let _busy = busy();
    write_backup(state, target)?;
    startup::log(&format!("Backup saved: {}", target.display()));
    file_dto(target)
}

/// Checks that `path` is a backup this version can restore.
pub fn inspect(state: &AppState, path: &Path) -> Result<BackupSummaryDto, CommandError> {
    let (digest, len) = AppState::hash_file(path)?;
    state.remember_inspected(path, digest, len);
    let opened = open_backup(state, path)?;
    Ok(BackupSummaryDto {
        created_at_ms: kemxtri_kernel::clock::js_timestamp_ms(opened.manifest.created_at_ms),
        version: opened.manifest.version,
    })
}

/// Print history recorded after the backup was taken: issued codes, export
/// locks (with their events), and export runs. A whole-database restore
/// would silently roll these back (the same codes could print again), so
/// restore re-applies them for wristbands the restored data still holds.
type PreservedCode = (String, String, String, String, String, i64, Option<i64>);
type PreservedRun = (String, String, String, String, i64, i64, i64, i64, i64);

struct Preserved {
    codes: Vec<PreservedCode>,
    locks: Vec<(String, i64, i64)>,
    events: Vec<(String, String, i64)>,
    runs: Vec<PreservedRun>,
}

fn capture_preserved(conn: &Connection) -> Result<Preserved, CommandError> {
    let codes = {
        let mut stmt = conn
            .prepare(
                "SELECT code, wristband_id, project_id, source, status, issued_at_ms, \
                 retired_at_ms FROM dataset_issued_codes",
            )
            .map_err(DbError::from)?;
        stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?
    };
    let locks = {
        let mut stmt = conn
            .prepare("SELECT wristband_id, locked_at_ms, exported FROM dataset_locks")
            .map_err(DbError::from)?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(DbError::from)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::from)?
    };
    let events = {
        let mut stmt = conn
            .prepare("SELECT wristband_id, action, at_ms FROM dataset_lock_events ORDER BY id")
            .map_err(DbError::from)?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(DbError::from)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(DbError::from)?
    };
    let runs = {
        let mut stmt = conn
            .prepare(
                "SELECT id, wristband_id, project_id, scope, first_row, last_row, \
                 first_sheet, last_sheet, generated_at_ms FROM export_runs",
            )
            .map_err(DbError::from)?;
        stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            ))
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?
    };
    Ok(Preserved {
        codes,
        locks,
        events,
        runs,
    })
}

fn apply_preserved(conn: &Connection, kept: &Preserved) -> Result<(), CommandError> {
    let tx = conn.unchecked_transaction().map_err(DbError::from)?;
    let wristband_exists = |id: &str| -> Result<bool, CommandError> {
        Ok(tx
            .query_row(
                "SELECT 1 FROM projects_wristbands WHERE id = ?1",
                [id],
                |_| Ok(()),
            )
            .optional()
            .map_err(DbError::from)?
            .is_some())
    };
    for (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms) in &kept.codes
    {
        if wristband_exists(wristband_id)? {
            tx.execute(
                "INSERT OR IGNORE INTO dataset_issued_codes \
                 (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    code,
                    wristband_id,
                    project_id,
                    source,
                    status,
                    issued_at_ms,
                    retired_at_ms
                ],
            )
            .map_err(DbError::from)?;
        }
    }
    for (wristband_id, locked_at_ms, exported) in &kept.locks {
        if !wristband_exists(wristband_id)? {
            continue;
        }
        let current = tx
            .query_row(
                "SELECT locked_at_ms, exported FROM dataset_locks WHERE wristband_id = ?1",
                [wristband_id],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(DbError::from)?;
        let applies = match current {
            None => true,
            Some((at_ms, was_exported)) => {
                *locked_at_ms > at_ms
                    || (*locked_at_ms == at_ms && *exported == 1 && was_exported == 0)
            }
        };
        if applies {
            tx.execute(
                "INSERT INTO dataset_locks (wristband_id, locked_at_ms, exported) \
                 VALUES (?1, ?2, ?3) \
                 ON CONFLICT(wristband_id) DO UPDATE SET \
                 locked_at_ms = excluded.locked_at_ms, exported = excluded.exported",
                params![wristband_id, locked_at_ms, exported],
            )
            .map_err(DbError::from)?;
            tx.execute(
                "DELETE FROM dataset_lock_events WHERE wristband_id = ?1",
                [wristband_id],
            )
            .map_err(DbError::from)?;
            for (event_wristband, action, at_ms) in &kept.events {
                if event_wristband == wristband_id {
                    tx.execute(
                        "INSERT INTO dataset_lock_events (wristband_id, action, at_ms) \
                         VALUES (?1, ?2, ?3)",
                        params![event_wristband, action, at_ms],
                    )
                    .map_err(DbError::from)?;
                }
            }
        }
    }
    for (
        id,
        wristband_id,
        project_id,
        scope,
        first_row,
        last_row,
        first_sheet,
        last_sheet,
        generated_at_ms,
    ) in &kept.runs
    {
        if wristband_exists(wristband_id)? {
            tx.execute(
                "INSERT OR IGNORE INTO export_runs \
                 (id, wristband_id, project_id, scope, first_row, last_row, first_sheet, \
                 last_sheet, generated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    id,
                    wristband_id,
                    project_id,
                    scope,
                    first_row,
                    last_row,
                    first_sheet,
                    last_sheet,
                    generated_at_ms
                ],
            )
            .map_err(DbError::from)?;
        }
    }
    tx.commit().map_err(DbError::from)?;
    Ok(())
}

/// Replaces all data with the backup at `path`. The current data is backed
/// up first; nothing changes unless every step before the swap succeeds.
pub fn restore(state: &AppState, path: &Path) -> Result<(), CommandError> {
    let (digest, len) = AppState::hash_file(path)?;
    state.verify_inspected(path, &digest, len)?;
    // Holding the generation slot keeps Generate from starting meanwhile: a
    // run would record its export into the data being replaced.
    let _slot = claim_generation(state, Message::new("error.backup.whileGenerating"))?;
    let mut opened = open_backup(state, path)?;
    let _busy = busy();

    // Bring the backup's database up to this version, outside the live one.
    {
        let mut conn = Connection::open(&opened.db).map_err(|_| not_a_backup())?;
        migrate(&mut conn, &all_migrations(), &SystemClock)?;
        // An older backup can hold runs of wristbands deleted back then.
        cascade::remove_orphan_runs(&conn)?;
    }

    // Artwork files first: adding files never harms the current data.
    add_missing_assets(&mut opened.archive, &state.assets_dir, not_a_backup)?;

    // From the safety backup to the swap, the database stays locked, so no
    // change can slip in between and be lost.
    let safety = unused_path(
        &backup_dir(state),
        &format!(
            "{AUTOMATIC_PREFIX}before restore {}",
            minute_stamp(startup::local_now())
        ),
    );
    let mut conn = state.lock_db()?;
    write_backup_locked(state, &conn, &safety)?;
    // Print history recorded after this backup (issued codes, locks, runs)
    // must not be rolled back by the swap: capture it now, re-apply after.
    let preserved = capture_preserved(&conn)?;
    // SQLite's backup API copies the pages into the open connection in one
    // transaction: every later command sees the restored data, and a
    // failure leaves the current data as it was.
    conn.restore(MAIN_DB, &opened.db, None::<fn(rusqlite::backup::Progress)>)
        .map_err(DbError::from)?;
    apply_preserved(&conn, &preserved)?;
    drop(conn);
    startup::log(&format!(
        "Restored {} (made by {} at {} ms); the data before it is in {}",
        path.display(),
        opened.manifest.version,
        opened.manifest.created_at_ms,
        safety.display()
    ));
    Ok(())
}

/// At startup: today's automatic backup when there is data and none yet,
/// then only the newest [`KEEP_AUTOMATIC`] are kept. Failures are logged.
pub fn daily(state: &AppState) {
    remove_stale_temp(&state.data_dir);
    let dir = backup_dir(state);
    let target = dir.join(automatic_name(startup::local_now()));
    let result = (|| -> Result<bool, CommandError> {
        // A planted link at today's predictable name must not suppress the
        // backup: remove the link itself and proceed. A real file (or a
        // directory) at the name means today's slot is taken.
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let _ = fs::remove_file(&target);
            }
            Ok(_) => return Ok(false),
            Err(_) => {}
        }
        // An empty database is not worth a slot: after an accident that
        // empties the data, the good backups must not be pushed out.
        let has_data = {
            let conn = state.lock_db()?;
            !Projects::new(&conn, &SystemClock)
                .list_projects()?
                .is_empty()
        };
        if !has_data {
            return Ok(false);
        }
        let _busy = busy();
        write_backup(state, &target)?;
        Ok(true)
    })();
    match result {
        Ok(true) => startup::log(&format!("Automatic backup: {}", target.display())),
        Ok(false) => {}
        Err(error) => startup::log(&format!("Automatic backup failed: {error}")),
    }
    prune(&dir);
}

/// Takes the slot Generate uses, so no run starts while data is replaced
/// (a run would record its export into data that is going away).
pub(crate) fn claim_generation<'a>(
    state: &'a AppState,
    busy: Message,
) -> Result<GenerationSlot<'a>, CommandError> {
    state
        .generation
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .map_err(|_| CommandError::conflict("file", busy))?;
    Ok(GenerationSlot(state))
}

/// Frees the generation slot when dropped.
pub(crate) struct GenerationSlot<'a>(&'a AppState);

impl Drop for GenerationSlot<'_> {
    fn drop(&mut self) {
        self.0.generation.running.store(false, Ordering::SeqCst);
    }
}

fn busy() -> MutexGuard<'static, ()> {
    BUSY.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Backs up to `target` (the database is locked only for the snapshot).
fn write_backup(state: &AppState, target: &Path) -> Result<(), CommandError> {
    let scratch = Scratch::new(&state.data_dir)?;
    let snapshot = scratch.0.join(DB_ENTRY);
    let (schema, referenced) = {
        let conn = state.lock_db()?;
        take_snapshot(state, &conn, &snapshot)?
    };
    zip_to(state, target, schema, &snapshot, &referenced)
}

/// Backs up to `target` with the database already locked by the caller.
fn write_backup_locked(
    state: &AppState,
    conn: &Connection,
    target: &Path,
) -> Result<(), CommandError> {
    let scratch = Scratch::new(&state.data_dir)?;
    let snapshot = scratch.0.join(DB_ENTRY);
    let (schema, referenced) = take_snapshot(state, conn, &snapshot)?;
    zip_to(state, target, schema, &snapshot, &referenced)
}

/// Copies the database to `snapshot`; returns its schema. Artwork files the
/// data refers to but that are missing are logged.
fn take_snapshot(
    state: &AppState,
    conn: &Connection,
    snapshot: &Path,
) -> Result<(BTreeMap<String, u32>, Vec<String>), CommandError> {
    conn.backup(MAIN_DB, snapshot, None::<fn(rusqlite::backup::Progress)>)
        .map_err(DbError::from)?;
    let referenced = referenced_assets(conn, &state.assets_dir)?;
    for name in &referenced {
        if !state.assets_dir.join(name).is_file() {
            startup::log(&format!("Backup: artwork file {name} is missing; skipped"));
        }
    }
    Ok((
        applied_migrations(conn)?
            .into_iter()
            .map(|m| (m.module, m.version))
            .collect(),
        referenced,
    ))
}

/// A staging path next to `target` that no other writer can predict:
/// `<name>.<pid>-<nanos>.partial`, created exclusively by the caller.
fn unique_partial(target: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}-{}.partial", std::process::id(), nanos));
    target.with_file_name(name)
}

/// The manifest, the snapshot and the artwork files, zipped to `target`
/// through a partial file, so `target` is either whole or untouched.
fn zip_to(
    state: &AppState,
    target: &Path,
    schema: BTreeMap<String, u32>,
    snapshot: &Path,
    referenced: &[String],
) -> Result<(), CommandError> {
    let manifest = Manifest {
        app: APP_NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        created_at_ms: SystemClock.now_unix_ms(),
        schema,
    };

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(file_error)?;
    }
    let partial = unique_partial(target);
    // Only artwork the database still references goes into the portable
    // zip: files orphaned by a same-session delete wait for the startup
    // sweep and must not be carried into backups.
    let keep: std::collections::HashSet<&str> = referenced.iter().map(String::as_str).collect();
    let assets: Vec<(String, PathBuf)> = asset_files(&state.assets_dir)
        .into_iter()
        .filter(|(name, _)| keep.contains(name.as_str()))
        .collect();
    let written = zip_backup(&partial, &manifest, snapshot, &assets)
        .and_then(|()| fs::rename(&partial, target).map_err(file_error));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written
}

fn zip_backup(
    to: &Path,
    manifest: &Manifest,
    snapshot: &Path,
    assets: &[(String, PathBuf)],
) -> Result<(), CommandError> {
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);
    let mut zip = ZipWriter::new(File::create_new(to).map_err(file_error)?);
    zip.start_file(MANIFEST, deflated).map_err(file_error)?;
    let json = serde_json::to_vec_pretty(manifest).map_err(file_error)?;
    zip.write_all(&json).map_err(file_error)?;
    zip.start_file(DB_ENTRY, deflated).map_err(file_error)?;
    io::copy(&mut File::open(snapshot).map_err(file_error)?, &mut zip).map_err(file_error)?;
    for (name, path) in assets {
        zip.start_file(format!("{ASSETS_PREFIX}{name}"), deflated)
            .map_err(file_error)?;
        io::copy(&mut File::open(path).map_err(file_error)?, &mut zip).map_err(file_error)?;
    }
    zip.finish()
        .map_err(file_error)?
        .sync_all()
        .map_err(file_error)
}

/// A backup file opened and checked, its database extracted.
struct Opened {
    manifest: Manifest,
    archive: ZipArchive<File>,
    db: PathBuf,
    /// Removed (with the extracted database) when this is dropped.
    _scratch: Scratch,
}

fn open_backup(state: &AppState, path: &Path) -> Result<Opened, CommandError> {
    let file = File::open(path).map_err(|error| {
        CommandError::validation(
            "file",
            Message::new("error.backup.cantOpen").with("detail", error.to_string()),
        )
    })?;
    let mut archive = ZipArchive::new(file).map_err(|_| not_a_backup())?;
    let manifest: Manifest = {
        let entry = archive.by_name(MANIFEST).map_err(|_| not_a_backup())?;
        serde_json::from_reader(entry.take(1024 * 1024)).map_err(|_| not_a_backup())?
    };
    if manifest.app != APP_NAME {
        return Err(not_a_backup());
    }
    let modules = all_migrations();
    let known = |module: &str, version: u32| {
        modules
            .iter()
            .any(|m| m.module == module && version as usize <= m.steps.len())
    };
    if !manifest.schema.iter().all(|(m, v)| known(m, *v)) {
        return Err(newer_backup());
    }

    let scratch = Scratch::new(&state.data_dir)?;
    let db = scratch.0.join(DB_ENTRY);
    {
        let mut entry = archive.by_name(DB_ENTRY).map_err(|_| not_a_backup())?;
        let mut out = File::create(&db).map_err(file_error)?;
        if !copy_limited(&mut entry, &mut out, MAX_DB_BYTES).map_err(|_| not_a_backup())? {
            return Err(not_a_backup());
        }
    }
    {
        let conn = Connection::open(&db).map_err(|_| not_a_backup())?;
        let applied = applied_migrations(&conn).map_err(|_| not_a_backup())?;
        if !applied.iter().any(|m| m.module == "system") {
            return Err(not_a_backup());
        }
        match ensure_not_newer(&conn, &modules) {
            Ok(()) => {}
            Err(DbError::NewerData) => return Err(newer_backup()),
            Err(_) => return Err(not_a_backup()),
        }
    }
    Ok(Opened {
        manifest,
        archive,
        db,
        _scratch: scratch,
    })
}

/// Asset file names the database refers to.
fn referenced_assets(conn: &Connection, assets_dir: &Path) -> Result<Vec<String>, CommandError> {
    let artworks = Artworks::new(conn, &SystemClock, assets_dir);
    let mut names = Vec::new();
    for wristband in Projects::new(conn, &SystemClock).list_wristbands(None)? {
        if let Some(artwork) = artworks.get(&wristband.id)? {
            let extension = match artwork.kind {
                ArtworkKindDto::Pdf => "pdf",
                ArtworkKindDto::Png => "png",
                ArtworkKindDto::Jpeg => "jpg",
            };
            names.push(format!("{}.{extension}", artwork.sha256));
        }
    }
    Ok(names)
}

/// The asset files in `dir`, by name.
fn asset_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            (is_asset_name(&name) && entry.path().is_file()).then(|| (name, entry.path()))
        })
        .collect();
    files.sort();
    files
}

/// Copies at most `limit` bytes; `Ok(false)` when `from` holds more.
pub(crate) fn copy_limited(
    from: &mut impl Read,
    to: &mut impl Write,
    limit: u64,
) -> io::Result<bool> {
    let copied = io::copy(&mut from.by_ref().take(limit), to)?;
    if copied < limit {
        return Ok(true);
    }
    Ok(from.read(&mut [0u8; 1])? == 0)
}

/// SHA-256 hex of the file at `path`, streamed.
fn file_sha256(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Copies the `assets/` entries of `archive` that `assets_dir` lacks;
/// existing files are kept. Each file goes through a partial name, is
/// installed only when its bytes hash to the name's digest, and the entry
/// count and total installed bytes stay within the aggregate caps. An
/// entry past [`MAX_ASSET_BYTES`] fails with `too_large()`.
pub(crate) fn add_missing_assets(
    archive: &mut ZipArchive<File>,
    assets_dir: &Path,
    too_large: fn() -> CommandError,
) -> Result<(), CommandError> {
    fs::create_dir_all(assets_dir).map_err(file_error)?;
    let mut installed_entries: usize = 0;
    let mut installed_bytes: u64 = 0;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(file_error)?;
        let full_name = entry.name().map_err(file_error)?.into_owned();
        let Some(name) = full_name.strip_prefix(ASSETS_PREFIX) else {
            continue;
        };
        if !is_asset_name(name) {
            continue;
        }
        let target = assets_dir.join(name);
        if target.exists() {
            continue;
        }
        installed_entries += 1;
        if installed_entries > MAX_ASSET_ENTRIES
            || installed_bytes.saturating_add(entry.size()) > MAX_TOTAL_ASSET_BYTES
        {
            return Err(too_large());
        }
        let declared_size = entry.size();
        let partial = assets_dir.join(format!("{name}.restore.tmp"));
        let whole = File::create(&partial).and_then(|mut out| {
            let whole = copy_limited(&mut entry, &mut out, MAX_ASSET_BYTES)?;
            out.sync_all()?;
            Ok(whole)
        });
        let whole = match whole {
            Ok(whole) => whole,
            Err(error) => {
                let _ = fs::remove_file(&partial);
                return Err(file_error(error));
            }
        };
        if !whole {
            let _ = fs::remove_file(&partial);
            return Err(too_large());
        }
        // The name is a content address: bytes that do not hash to it are
        // not the artwork the database rows refer to. Reject before rename.
        let expected = name
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match file_sha256(&partial) {
            Ok(digest) if digest == expected => {}
            Ok(_) => {
                let _ = fs::remove_file(&partial);
                return Err(file_error(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "asset digest mismatch",
                )));
            }
            Err(error) => {
                let _ = fs::remove_file(&partial);
                return Err(file_error(error));
            }
        }
        fs::rename(&partial, &target).map_err(|error| {
            let _ = fs::remove_file(&partial);
            file_error(error)
        })?;
        installed_bytes = installed_bytes.saturating_add(declared_size);
    }
    Ok(())
}

/// `<64 hex>.pdf|png|jpg`: the only names the asset store writes.
pub(crate) fn is_asset_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(hash, extension)| {
        hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(extension, "pdf" | "png" | "jpg")
    })
}

/// The `.zip` files in `dir`, by name.
fn zip_files(dir: &Path) -> Vec<(String, PathBuf)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            (name.to_ascii_lowercase().ends_with(".zip") && entry.path().is_file())
                .then(|| (name, entry.path()))
        })
        .collect()
}

/// The file, timed by its manifest when it is a KEMXTRI backup, else by
/// when it was last changed.
fn file_dto(path: &Path) -> Result<BackupFileDto, CommandError> {
    let meta = fs::metadata(path).map_err(file_error)?;
    let manifest = read_manifest(path);
    let created_at_ms = manifest.as_ref().map_or_else(
        || {
            meta.modified()
                .ok()
                .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                .map_or(0.0, |d| d.as_millis() as f64)
        },
        |m| kemxtri_kernel::clock::js_timestamp_ms(m.created_at_ms),
    );
    Ok(BackupFileDto {
        path: path.display().to_string(),
        created_at_ms,
        size_bytes: meta.len() as f64,
        is_backup: manifest.is_some(),
    })
}

/// The manifest of the KEMXTRI backup at `path`, if it is one.
fn read_manifest(path: &Path) -> Option<Manifest> {
    let mut archive = ZipArchive::new(File::open(path).ok()?).ok()?;
    let entry = archive.by_name(MANIFEST).ok()?;
    let manifest: Manifest = serde_json::from_reader(entry.take(1024 * 1024)).ok()?;
    (manifest.app == APP_NAME).then_some(manifest)
}

/// `KEMXTRI backup 2026-11-24.zip`.
fn automatic_name(at: OffsetDateTime) -> String {
    format!(
        "{AUTOMATIC_PREFIX}{:04}-{:02}-{:02}.zip",
        at.year(),
        u8::from(at.month()),
        at.day()
    )
}

/// An automatic daily backup's name (not a "before restore" one). The date
/// must be a real calendar date, so planted far-future names (9999-99-99)
/// cannot sort ahead of genuine backups and evict them in prune.
fn is_automatic(name: &str) -> bool {
    let Some(date) = name
        .strip_prefix(AUTOMATIC_PREFIX)
        .and_then(|rest| rest.strip_suffix(".zip"))
    else {
        return false;
    };
    let pattern_ok = date.len() == 10
        && date.char_indices().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == '-'
            } else {
                c.is_ascii_digit()
            }
        });
    if !pattern_ok {
        return false;
    }
    let year: i64 = date[..4].parse().unwrap_or(0);
    let month: i64 = date[5..7].parse().unwrap_or(0);
    let day: i64 = date[8..10].parse().unwrap_or(0);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    (1..=days_in_month).contains(&day)
}

/// `2026-11-24 0905`.
fn minute_stamp(at: OffsetDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute()
    )
}

/// `dir\{stem}.zip`, or `{stem} (2).zip`, … when taken: a second restore in
/// the same minute must not replace the first one's safety backup.
fn unused_path(dir: &Path, stem: &str) -> PathBuf {
    (1..)
        .map(|n| match n {
            1 => dir.join(format!("{stem}.zip")),
            n => dir.join(format!("{stem} ({n}).zip")),
        })
        .find(|path| !path.exists())
        .unwrap_or_else(|| dir.join(format!("{stem}.zip")))
}

/// Deletes all but the newest [`KEEP_AUTOMATIC`] automatic backups (their
/// names sort by date).
fn prune(dir: &Path) {
    let mut automatic: Vec<_> = zip_files(dir)
        .into_iter()
        .filter(|(name, path)| is_automatic(name) && read_manifest(path).is_some())
        .collect();
    automatic.sort_by(|a, b| b.0.cmp(&a.0));
    for (name, path) in automatic.into_iter().skip(KEEP_AUTOMATIC) {
        match fs::remove_file(&path) {
            Ok(()) => startup::log(&format!("Old automatic backup deleted: {name}")),
            Err(error) => startup::log(&format!("Couldn't delete old backup {name}: {error}")),
        }
    }
}

/// Leftovers of a backup or restore cut short in an earlier run (the app
/// runs once at a time). This run's own folders are left alone.
fn remove_stale_temp(data_dir: &Path) {
    let own = format!("{TEMP_PREFIX}{}-", std::process::id());
    for entry in fs::read_dir(data_dir).into_iter().flatten().flatten() {
        let stale = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(TEMP_PREFIX) && !name.starts_with(&own));
        if stale && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// A private temporary folder in the data folder, removed when dropped.
pub(crate) struct Scratch(PathBuf);

impl Scratch {
    pub(crate) fn new(data_dir: &Path) -> Result<Self, CommandError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = data_dir.join(format!("{TEMP_PREFIX}{}-{nanos}", std::process::id()));
        fs::create_dir_all(&path).map_err(file_error)?;
        Ok(Self(path))
    }

    /// The folder.
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn not_a_backup() -> CommandError {
    CommandError::validation("file", Message::new("error.backup.notABackup"))
}

fn newer_backup() -> CommandError {
    CommandError::validation("file", Message::new("error.backup.newer"))
}

pub(crate) fn file_error(error: impl std::fmt::Display) -> CommandError {
    CommandError::file_io(error)
}
