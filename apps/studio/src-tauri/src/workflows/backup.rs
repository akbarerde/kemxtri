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
use rusqlite::{Connection, MAIN_DB};
use serde::{Deserialize, Serialize};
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
    // SQLite's backup API copies the pages into the open connection in one
    // transaction: every later command sees the restored data, and a
    // failure leaves the current data as it was.
    conn.restore(MAIN_DB, &opened.db, None::<fn(rusqlite::backup::Progress)>)
        .map_err(DbError::from)?;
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
        if target.exists() {
            return Ok(false);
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
    let schema = {
        let conn = state.lock_db()?;
        take_snapshot(state, &conn, &snapshot)?
    };
    zip_to(state, target, schema, &snapshot)
}

/// Backs up to `target` with the database already locked by the caller.
fn write_backup_locked(
    state: &AppState,
    conn: &Connection,
    target: &Path,
) -> Result<(), CommandError> {
    let scratch = Scratch::new(&state.data_dir)?;
    let snapshot = scratch.0.join(DB_ENTRY);
    let schema = take_snapshot(state, conn, &snapshot)?;
    zip_to(state, target, schema, &snapshot)
}

/// Copies the database to `snapshot`; returns its schema. Artwork files the
/// data refers to but that are missing are logged.
fn take_snapshot(
    state: &AppState,
    conn: &Connection,
    snapshot: &Path,
) -> Result<BTreeMap<String, u32>, CommandError> {
    conn.backup(MAIN_DB, snapshot, None::<fn(rusqlite::backup::Progress)>)
        .map_err(DbError::from)?;
    for name in referenced_assets(conn, &state.assets_dir)? {
        if !state.assets_dir.join(&name).is_file() {
            startup::log(&format!("Backup: artwork file {name} is missing; skipped"));
        }
    }
    Ok(applied_migrations(conn)?
        .into_iter()
        .map(|m| (m.module, m.version))
        .collect())
}

/// The manifest, the snapshot and the artwork files, zipped to `target`
/// through a partial file, so `target` is either whole or untouched.
fn zip_to(
    state: &AppState,
    target: &Path,
    schema: BTreeMap<String, u32>,
    snapshot: &Path,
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
    let mut partial_name = target.file_name().unwrap_or_default().to_os_string();
    partial_name.push(".partial");
    let partial = target.with_file_name(partial_name);
    let written = zip_backup(
        &partial,
        &manifest,
        snapshot,
        &asset_files(&state.assets_dir),
    )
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
    let mut zip = ZipWriter::new(File::create(to).map_err(file_error)?);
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

/// Copies the `assets/` entries of `archive` that `assets_dir` lacks;
/// existing files are kept. Each file goes through a partial name. An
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
        let written =
            File::create(assets_dir.join(format!("{name}.restore.tmp"))).and_then(|mut out| {
                let whole = copy_limited(&mut entry, &mut out, MAX_ASSET_BYTES)?;
                out.sync_all()?;
                Ok(whole)
            });
        let partial = assets_dir.join(format!("{name}.restore.tmp"));
        let moved = written.and_then(|whole| {
            if whole {
                fs::rename(&partial, &target).map(|()| true)
            } else {
                Ok(false)
            }
        });
        match moved {
            Ok(true) => {
                installed_bytes = installed_bytes.saturating_add(declared_size);
            }
            Ok(false) => {
                let _ = fs::remove_file(&partial);
                return Err(too_large());
            }
            Err(error) => {
                let _ = fs::remove_file(&partial);
                return Err(file_error(error));
            }
        }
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

/// An automatic daily backup's name (not a "before restore" one).
fn is_automatic(name: &str) -> bool {
    name.strip_prefix(AUTOMATIC_PREFIX)
        .and_then(|rest| rest.strip_suffix(".zip"))
        .is_some_and(|date| {
            date.len() == 10
                && date.char_indices().all(|(i, c)| {
                    if i == 4 || i == 7 {
                        c == '-'
                    } else {
                        c.is_ascii_digit()
                    }
                })
        })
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
        .filter(|(name, _)| is_automatic(name))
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
