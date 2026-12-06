//! The Owner's copy of the server's backups.
//!
//! An Owner's Console pulls the newest nightly backup (the database dump and
//! the list of files) and mirrors the server's file store by SHA-256 into
//! `%APPDATA%\KEMXTRI Console\server-backups\`. It runs every six hours and
//! on "Pull now", for an Owner session only (a Staff session just learns it
//! is not an Owner).
//!
//! A PC that was offline for a week fetches only the newest dump, not one per
//! night, plus the files it does not have yet. Local sets expire after 30 days.
//!
//! Every download is cut into ranges of [`CHUNK`] bytes, each its own request
//! with a timeout on each read. A stalled line therefore fails within a minute and
//! resumes where it stopped, while a slow but moving transfer is never cut by
//! a total time limit.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use kemxtri_desktop_session as session;
use kemxtri_kernel::{
    backup_retention,
    clock::{Clock, SystemClock},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::state::{AppState, BACKUP_SERVER};

/// The API version this app speaks (see `@kemxtri/auth-client/session`).
const API_VERSION: u64 = 1;
/// How often the loop pulls.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// How soon a pull that did not work is tried again.
pub const RETRY: Duration = Duration::from_secs(30 * 60);
/// Bytes per ranged request.
const CHUNK: u64 = 4 * 1024 * 1024;
/// Maximum wait for the next bytes of a download.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const RETRIES: u32 = 5;
static PULLING: Mutex<()> = Mutex::new(());
static DUMP_CHECKS: Mutex<BTreeMap<PathBuf, DumpCheck>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Copy, PartialEq, Eq)]
struct DumpVersion {
    volume: u64,
    index: u64,
    len: u64,
    modified: (u64, u64),
    created_or_changed: (u64, u64),
}

#[derive(Clone)]
struct DumpCheck {
    version: Option<DumpVersion>,
    sha256: String,
    checked_at: Instant,
}

/// What the Settings page shows.
#[derive(Debug, Clone, Default, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct BackupStatus {
    /// `never`, `ok`, `offline`, `signedOut`, `notOwner`, `outdated` or `failed`.
    pub state: String,
    pub detail: Option<String>,
    /// Unix ms of the last try and of the last one that worked.
    pub last_attempt_ms: Option<f64>,
    pub last_success_ms: Option<f64>,
    /// The newest backup this PC holds.
    pub newest_date: Option<String>,
    pub newest_size: Option<f64>,
    /// Dumps kept, and files mirrored.
    pub kept: u32,
    pub files: u32,
    pub folder: String,
}

fn folder(state: &AppState) -> PathBuf {
    state.data_dir.join("server-backups")
}

pub fn now_ms() -> f64 {
    SystemClock.now_unix_ms() as f64
}

pub fn saved_status(state: &AppState) -> BackupStatus {
    fs::read(folder(state).join("status.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn status(state: &AppState) -> BackupStatus {
    let dir = folder(state);
    let mut status = saved_status(state);
    if status.state.is_empty() {
        status.state = "never".into();
    }
    status.folder = dir.display().to_string();
    // The folder is the truth about what is held.
    let dumps = dumps_in(&dir, SystemClock.now_unix_ms());
    status.kept = dumps.len() as u32;
    status.newest_date = dumps.last().cloned();
    status.newest_size = dumps
        .last()
        .and_then(|date| fs::metadata(dir.join(dump_name(date))).ok())
        .map(|meta| meta.len() as f64);
    status.files = fs::read_dir(dir.join("files")).map_or(0, |entries| {
        entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".kemxtri"))
            .count() as u32
    });
    status
}

fn save(state: &AppState, status: &BackupStatus) {
    let dir = folder(state);
    let _ = fs::create_dir_all(&dir);
    if let Ok(bytes) = serde_json::to_vec_pretty(status) {
        let _ = fs::write(dir.join("status.json"), bytes);
    }
}

fn dump_name(date: &str) -> String {
    format!("kemxtri-{date}.dump")
}

fn manifest_name(date: &str) -> String {
    format!("files-{date}.json")
}

/// Dates of the available dumps in `dir`, oldest first.
fn dumps_in(dir: &Path, now_ms: i64) -> Vec<String> {
    let mut checks = DUMP_CHECKS
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut next_checks = BTreeMap::new();
    let mut dates: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let date = name.strip_prefix("kemxtri-")?.strip_suffix(".dump")?;
            if !valid_date(date) {
                return None;
            }
            let published = dir.join(manifest_name(date));
            let manifest = local_manifest(&published, date).ok()??;
            if backup_retention::expired(date, manifest.created_at_ms, now_ms)
                || !entry.file_type().ok()?.is_file()
            {
                return None;
            }
            let dump = entry.path();
            let check = check_dump(&dump, manifest.dump_size, checks.get(&dump))?;
            let matches = check.sha256 == manifest.dump_sha256;
            next_checks.insert(dump, check);
            matches.then(|| date.to_owned())
        })
        .collect();
    *checks = next_checks;
    dates.sort();
    dates
}

#[cfg(windows)]
fn dump_version(file: &File) -> Option<DumpVersion> {
    let info = winapi_util::file::information(file).ok()?;
    (info.file_index() != 0).then_some(DumpVersion {
        volume: info.volume_serial_number(),
        index: info.file_index(),
        len: info.file_size(),
        modified: (info.last_write_time()?, 0),
        created_or_changed: (info.creation_time()?, 0),
    })
}

#[cfg(unix)]
fn dump_version(file: &File) -> Option<DumpVersion> {
    use std::os::unix::fs::MetadataExt;
    let metadata = file.metadata().ok()?;
    Some(DumpVersion {
        volume: metadata.dev(),
        index: metadata.ino(),
        len: metadata.len(),
        modified: (metadata.mtime() as u64, metadata.mtime_nsec() as u64),
        created_or_changed: (metadata.ctime() as u64, metadata.ctime_nsec() as u64),
    })
}

#[cfg(not(any(windows, unix)))]
fn dump_version(_file: &File) -> Option<DumpVersion> {
    None
}

fn check_dump(path: &Path, size: u64, cached: Option<&DumpCheck>) -> Option<DumpCheck> {
    let mut file = File::open(path).ok()?;
    let version = dump_version(&file);
    if version.is_some_and(|version| version.len != size) {
        return None;
    }
    if let Some(cached) = cached
        && version.is_some()
        && version == cached.version
        && cached.checked_at.elapsed() < EVERY
    {
        return Some(cached.clone());
    }
    let (sha256, actual_size) = sha256_from(&mut file).ok()?;
    (actual_size == size && version == dump_version(&file)).then(|| DumpCheck {
        version,
        sha256,
        checked_at: Instant::now(),
    })
}

/// Why a pull stopped.
enum Stop {
    Offline(String),
    SignedOut,
    NotOwner,
    Outdated,
    Failed(String),
}

struct Link {
    base_url: String,
    token: String,
    device_id: String,
}

impl Link {
    fn open(state: &AppState) -> Result<Self, Stop> {
        let base_url = session::server_url(&state.data_dir, state.default_server_url);
        let token = session::get_session(&state.keychain_id, &base_url)
            .ok()
            .flatten()
            .ok_or(Stop::SignedOut)?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            token,
            device_id: session::device_id(&state.data_dir),
        })
    }

    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_connect(Some(REQUEST_TIMEOUT))
            .timeout_recv_response(Some(REQUEST_TIMEOUT))
            .timeout_per_read(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into()
    }

    fn rpc(&self, command: &str, args: Value) -> Result<Value, Stop> {
        let mut response = Self::agent()
            .post(format!("{}/api/v1/rpc/{command}", self.base_url))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-device-id", &self.device_id)
            .content_type("application/json")
            .send(args.to_string())
            .map_err(|error| Stop::Offline(error.to_string()))?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|error| Stop::Offline(error.to_string()))?;
        match status {
            200..300 => Ok(body),
            401 => Err(Stop::SignedOut),
            403 => Err(Stop::NotOwner),
            _ => Err(Stop::Failed(
                body["message"]
                    .as_str()
                    .unwrap_or("The server refused.")
                    .to_owned(),
            )),
        }
    }

    /// Downloads `path` (`size` bytes) into `target`, resuming a `.part` file,
    /// and checks its SHA-256 against `sha`.
    fn download(&self, path: &str, target: &Path, size: u64, sha: &str) -> Result<(), Stop> {
        let mut part_name = target.file_name().unwrap_or_default().to_os_string();
        part_name.push(".part");
        let part = target.with_file_name(part_name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| Stop::Failed(e.to_string()))?;
        }
        let mut have = fs::metadata(&part).map_or(0, |meta| meta.len());
        if have > size {
            let _ = fs::remove_file(&part);
            have = 0;
        }
        let mut failures = 0;
        while have < size {
            let end = (have + CHUNK).min(size) - 1;
            match self.chunk(path, have, end, &part) {
                Ok(read) => {
                    have += read;
                    failures = 0;
                }
                // Only a cut line is worth trying again, from where it stopped.
                Err(Stop::Offline(detail)) => {
                    let saved = fs::metadata(&part).map_or(0, |meta| meta.len().min(size));
                    failures = if saved > have { 0 } else { failures + 1 };
                    have = saved;
                    if failures > RETRIES {
                        return Err(Stop::Offline(detail));
                    }
                    std::thread::sleep(Duration::from_secs(1 << failures.min(4)));
                }
                Err(stop) => return Err(stop),
            }
        }
        if size == 0 {
            File::create(&part).map_err(|e| Stop::Failed(e.to_string()))?;
        }
        let (actual, _) = sha256_of(&part).map_err(|e| Stop::Failed(e.to_string()))?;
        if actual != sha {
            let _ = fs::remove_file(&part);
            return Err(Stop::Failed(format!("{path} arrived damaged")));
        }
        fs::rename(&part, target).map_err(|e| Stop::Failed(e.to_string()))
    }

    /// Appends bytes `start..=end` of `path` to `part`; returns how many.
    fn chunk(&self, path: &str, start: u64, end: u64, part: &Path) -> Result<u64, Stop> {
        let mut response = Self::agent()
            .get(format!("{}{path}", self.base_url))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-device-id", &self.device_id)
            .header("range", format!("bytes={start}-{end}"))
            .call()
            .map_err(|error| Stop::Offline(error.to_string()))?;
        let status = response.status().as_u16();
        match status {
            206 => {}
            401 => return Err(Stop::SignedOut),
            403 => return Err(Stop::NotOwner),
            _ => {
                return Err(Stop::Failed(format!(
                    "{path}: the server answered {status}"
                )));
            }
        }
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(part)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        // The file may hold more than `start` if an earlier chunk was cut
        // after writing some: cut it back to where this chunk starts.
        file.set_len(start)
            .map_err(|e| Stop::Failed(e.to_string()))?;
        file.seek(SeekFrom::Start(start))
            .map_err(|e| Stop::Failed(e.to_string()))?;
        let mut reader = response.body_mut().as_reader().take(end - start + 1);
        let mut buffer = vec![0_u8; 64 * 1024];
        let mut read_total = 0_u64;
        loop {
            let n = reader
                .read(&mut buffer)
                .map_err(|e| Stop::Offline(e.to_string()))?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n])
                .map_err(|e| Stop::Failed(e.to_string()))?;
            read_total += n as u64;
        }
        if read_total != end - start + 1 {
            return Err(Stop::Offline("the transfer was cut".into()));
        }
        file.sync_all().map_err(|e| Stop::Failed(e.to_string()))?;
        Ok(read_total)
    }
}

fn sha256_of(path: &Path) -> std::io::Result<(String, u64)> {
    sha256_from(File::open(path)?)
}

fn sha256_from(mut file: impl Read) -> std::io::Result<(String, u64)> {
    let mut hash = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut size = 0;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        size += n as u64;
    }
    Ok((hex_of(&hash.finalize()), size))
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn valid_sha(sha: &str) -> bool {
    sha.len() == 64
        && sha
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn valid_date(date: &str) -> bool {
    date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

#[derive(Deserialize)]
struct StoredFile {
    sha256: String,
    size: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    created_at_ms: Option<i64>,
    dump: String,
    dump_sha256: String,
    dump_size: u64,
    files: Vec<StoredFile>,
}

fn matches_file(path: &Path, sha: &str, size: u64) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() == size)
        && sha256_of(path).is_ok_and(|(digest, _)| digest == sha)
}

/// Retire local sets even when the server or credentials are unavailable.
fn pull_inner(state: &AppState) -> Result<String, Stop> {
    let dir = folder(state);
    fs::create_dir_all(dir.join("files")).map_err(|e| Stop::Failed(e.to_string()))?;
    let blocked =
        prune_expired(&dir, SystemClock.now_unix_ms()).map_err(|e| Stop::Failed(e.to_string()))?;
    let pulled = pull_remote(state, &dir, &blocked);
    if blocked.is_empty() {
        pulled
    } else {
        Err(Stop::Failed(format!(
            "Local backup maintenance will retry for {} date(s).",
            blocked.len()
        )))
    }
}

fn pull_remote(state: &AppState, dir: &Path, blocked: &BTreeSet<String>) -> Result<String, Stop> {
    let link = Link::open(state)?;
    let info = link.rpc("app_info", json!({}))?;
    if info["apiVersion"].as_u64() != Some(API_VERSION) {
        return Err(Stop::Outdated);
    }
    let listed = link.rpc("backups_list", json!({}))?;
    let invalid = || Stop::Failed("Invalid backup metadata from the server.".into());
    let mut fetched = 0;
    let mut checked = BTreeSet::new();
    let detail = match listed.as_array().ok_or_else(invalid)?.first() {
        Some(newest) => pull_snapshot(&link, dir, newest, blocked, &mut checked, &mut fetched)?,
        None => "The server has no backup yet.".into(),
    };
    let mut after = Value::Null;
    let mut inventory = Vec::new();
    let mut expected_inventory = None;
    let mut consistent = true;
    loop {
        let page = link.rpc("files_since", json!({ "after": after }))?;
        let files: Vec<StoredFile> =
            serde_json::from_value(page["files"].clone()).map_err(|_| invalid())?;
        if files.iter().any(|file| !valid_sha(&file.sha256)) {
            return Err(invalid());
        }
        let digest = page["inventorySha256"]
            .as_str()
            .filter(|sha| valid_sha(sha));
        consistent &= digest.is_some()
            && expected_inventory
                .as_deref()
                .is_none_or(|expected| Some(expected) == digest);
        expected_inventory = digest.map(str::to_owned);
        inventory.extend(files);
        match page["next"].as_str() {
            Some(next) if valid_sha(next) && after.as_str().is_none_or(|prev| prev < next) => {
                after = Value::String(next.to_owned())
            }
            Some(_) => return Err(invalid()),
            None => break,
        }
    }
    consistent &= expected_inventory.as_deref() == Some(inventory_checksum(&inventory).as_str());
    let live: BTreeSet<_> = inventory.iter().map(|file| file.sha256.clone()).collect();
    for file in inventory {
        fetched += mirror_file(&link, dir, file, &mut checked)?;
    }
    // Core v1 without the checksum has no stable snapshot proof. Its download
    // route also reports file read failures as 404, just like absent bundles.
    if consistent
        && link
            .rpc("files_since", json!({ "after": null }))
            .is_ok_and(|page| page["inventorySha256"].as_str() == expected_inventory.as_deref())
    {
        prune_current_mirror(state, &link.base_url, dir, &live);
    }
    Ok(format!("{detail}; {fetched} new file(s)."))
}

fn prune_current_mirror(state: &AppState, base_url: &str, dir: &Path, live: &BTreeSet<String>) {
    let _guard = BACKUP_SERVER
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let current_server = session::server_url(&state.data_dir, state.default_server_url);
    if current_server.trim_end_matches('/') == base_url {
        prune_mirror(dir, live);
    }
}

fn mirror_file(
    link: &Link,
    dir: &Path,
    file: StoredFile,
    checked: &mut BTreeSet<String>,
) -> Result<u32, Stop> {
    let sha = file.sha256;
    if !valid_sha(&sha) {
        return Err(Stop::Failed(
            "Invalid backup metadata from the server.".into(),
        ));
    }
    if checked.insert(sha.clone()) {
        let target = dir.join("files").join(format!("{sha}.kemxtri"));
        if !matches_file(&target, &sha, file.size) {
            link.download(&format!("/api/v1/files/{sha}"), &target, file.size, &sha)?;
            return Ok(1);
        }
    }
    Ok(0)
}

fn inventory_checksum(files: &[StoredFile]) -> String {
    let mut hash = Sha256::new();
    for file in files {
        hash.update(file.sha256.as_bytes());
        hash.update(file.size.to_be_bytes());
    }
    hex_of(&hash.finalize())
}

fn staged_dump(dir: &Path, date: &str, sha: &str) -> PathBuf {
    dir.join(format!("kemxtri-{date}.{sha}.staged"))
}

fn pull_snapshot(
    link: &Link,
    dir: &Path,
    newest: &Value,
    blocked: &BTreeSet<String>,
    checked: &mut BTreeSet<String>,
    fetched: &mut u32,
) -> Result<String, Stop> {
    let invalid = || Stop::Failed("Invalid backup metadata from the server.".into());
    let date = newest["date"]
        .as_str()
        .filter(|d| valid_date(d))
        .ok_or_else(invalid)?;
    if blocked.contains(date) {
        return Ok("The newest backup is awaiting local maintenance.".into());
    }
    if backup_retention::expired(
        date,
        newest["createdAtMs"].as_i64(),
        SystemClock.now_unix_ms(),
    ) {
        return Ok("The server has no backup within its retention period.".into());
    }
    for marker in [retired_manifest(dir, date), retired_stage(dir, date)] {
        if marker
            .try_exists()
            .map_err(|e| Stop::Failed(e.to_string()))?
        {
            return Err(Stop::Failed("Expired backup cleanup will retry.".into()));
        }
    }
    let dump = dir.join(dump_name(date));
    let sha = newest["dumpSha256"]
        .as_str()
        .filter(|s| valid_sha(s))
        .ok_or_else(invalid)?;
    let size = newest["dumpSize"].as_u64().ok_or_else(invalid)?;
    let manifest = dir.join(manifest_name(date));
    let part = manifest.with_extension("json.part");
    let parse = |bytes: &[u8]| {
        serde_json::from_slice::<Manifest>(bytes).ok().filter(|m| {
            m.dump == dump_name(date)
                && m.dump_sha256 == sha
                && m.dump_size == size
                && m.files.iter().all(|f| valid_sha(&f.sha256))
        })
    };
    let saved = fs::read(&manifest).ok().and_then(|bytes| parse(&bytes));
    let publish = saved.is_none();
    let snapshot = if let Some(saved) = saved {
        saved
    } else if let Some(staged) = fs::read(&part).ok().and_then(|bytes| parse(&bytes)) {
        staged
    } else {
        let mut response = Link::agent()
            .get(format!(
                "{}/api/v1/backups/{}",
                link.base_url,
                manifest_name(date)
            ))
            .header("authorization", format!("Bearer {}", link.token))
            .header("x-device-id", &link.device_id)
            .call()
            .map_err(|e| Stop::Offline(e.to_string()))?;
        if response.status().as_u16() != 200 {
            return Err(Stop::Failed(
                "The file list of the backup was refused.".into(),
            ));
        }
        let text = response
            .body_mut()
            .read_to_vec()
            .map_err(|e| Stop::Offline(e.to_string()))?;
        let checked = parse(&text).ok_or_else(invalid)?;
        let temporary = part.with_extension("part.tmp");
        fs::write(&temporary, text)
            .and_then(|()| fs::rename(temporary, &part))
            .map_err(|e| Stop::Failed(e.to_string()))?;
        checked
    };
    let needs_dump = !matches_file(&dump, sha, size);
    let staged = staged_dump(dir, date, sha);
    if needs_dump && !matches_file(&staged, sha, size) {
        link.download(
            &format!("/api/v1/backups/{}", dump_name(date)),
            &staged,
            size,
            sha,
        )?;
    }
    // A retained dump can refer to a file already removed from the live store.
    for file in snapshot.files {
        *fetched += mirror_file(link, dir, file, checked)?;
    }
    if needs_dump {
        if publish {
            preserve_previous(dir, date).map_err(|e| Stop::Failed(e.to_string()))?;
        }
        fs::rename(staged, dump).map_err(|e| Stop::Failed(e.to_string()))?;
    }
    if publish {
        fs::rename(part, manifest).map_err(|e| Stop::Failed(e.to_string()))?;
        recover_previous(dir, date, SystemClock.now_unix_ms())
            .map_err(|e| Stop::Failed(e.to_string()))?;
    }
    Ok(format!("Backup {date} ({size} bytes)"))
}

fn retired_manifest(dir: &Path, date: &str) -> PathBuf {
    dir.join(manifest_name(date)).with_extension("json.expired")
}

fn retired_stage(dir: &Path, date: &str) -> PathBuf {
    dir.join(manifest_name(date))
        .with_extension("json.part.expired")
}

fn read_manifest(path: &Path, date: &str) -> Option<Manifest> {
    let bytes = fs::read(path).ok()?;
    parse_manifest(&bytes, date)
}

fn parse_manifest(bytes: &[u8], date: &str) -> Option<Manifest> {
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    (manifest.dump == dump_name(date)
        && valid_sha(&manifest.dump_sha256)
        && manifest.files.iter().all(|file| valid_sha(&file.sha256)))
    .then_some(manifest)
}

fn local_manifest_bytes(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => fs::read(path).map(Some),
        Ok(_) => Err(std::io::Error::other("Invalid local backup manifest type")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn local_manifest(path: &Path, date: &str) -> std::io::Result<Option<Manifest>> {
    local_manifest_bytes(path)?
        .map(|bytes| {
            parse_manifest(&bytes, date)
                .ok_or_else(|| std::io::Error::other("Invalid local backup manifest"))
        })
        .transpose()
}

fn previous_dump(dir: &Path, date: &str, sha: &str) -> PathBuf {
    dir.join(format!("kemxtri-{date}.{sha}.previous"))
}

fn preserve_previous(dir: &Path, date: &str) -> std::io::Result<()> {
    let marker = dir.join(manifest_name(date));
    let Some(manifest) = read_manifest(&marker, date) else {
        return Ok(());
    };
    let dump = dir.join(dump_name(date));
    if !matches_file(&dump, &manifest.dump_sha256, manifest.dump_size) {
        return Ok(());
    }
    let saved = previous_dump(dir, date, &manifest.dump_sha256);
    if !matches_file(&saved, &manifest.dump_sha256, manifest.dump_size) {
        let pending = saved.with_extension("previous.tmp");
        remove_owned_file(&pending)?;
        if fs::hard_link(&dump, &pending).is_err() {
            fs::copy(&dump, &pending)?;
        }
        fs::rename(pending, saved)?;
    }
    let pending = marker.with_extension("json.previous.tmp");
    fs::copy(&marker, &pending)?;
    fs::rename(pending, marker.with_extension("json.previous"))
}

fn recover_previous(dir: &Path, date: &str, now_ms: i64) -> std::io::Result<()> {
    let published = dir.join(manifest_name(date));
    let previous = published.with_extension("json.previous");
    let Some(manifest) = local_manifest(&previous, date)? else {
        return Ok(());
    };
    let dump = dir.join(dump_name(date));
    let saved = previous_dump(dir, date, &manifest.dump_sha256);
    let stage_path = published.with_extension("json.part");
    let active = if fs::symlink_metadata(&stage_path).is_ok_and(|meta| meta.is_file()) {
        read_manifest(&stage_path, date)
            .filter(|stage| !backup_retention::expired(date, stage.created_at_ms, now_ms))
    } else {
        None
    };
    if backup_retention::expired(date, manifest.created_at_ms, now_ms) {
        if let Some(stage) = active.as_ref() {
            let staged = staged_dump(dir, date, &stage.dump_sha256);
            let canonical_verified =
                matches_stored_file(&dump, &stage.dump_sha256, stage.dump_size);
            if (canonical_verified
                || matches_stored_file(&staged, &stage.dump_sha256, stage.dump_size))
                && stage.files.iter().all(|file| {
                    let bundle = dir.join("files").join(format!("{}.kemxtri", file.sha256));
                    matches_stored_file(&bundle, &file.sha256, file.size)
                })
            {
                if !canonical_verified {
                    fs::rename(staged, &dump)?;
                }
                fs::rename(stage_path, &published)?;
            }
        }
        check_retired_dump(&saved, &manifest)?;
        remove_owned_file(&saved)?;
        return remove_owned_file(&previous);
    }
    check_retired_dump(&saved, &manifest)?;
    if read_manifest(&published, date)
        .is_some_and(|current| matches_file(&dump, &current.dump_sha256, current.dump_size))
    {
        remove_owned_file(&saved)?;
        return remove_owned_file(&previous);
    }

    if let Some(stage) = active
        && matches_stored_file(&dump, &stage.dump_sha256, stage.dump_size)
    {
        let staged = staged_dump(dir, date, &stage.dump_sha256);
        if !matches_stored_file(&staged, &stage.dump_sha256, stage.dump_size) {
            fs::rename(&dump, staged)?;
        }
    }

    // Keep the previous generation recoverable if either rename is interrupted.
    if !matches_file(&dump, &manifest.dump_sha256, manifest.dump_size) {
        fs::rename(&saved, &dump)?;
    }
    fs::rename(previous, published)?;
    remove_owned_file(&saved)
}

fn matches_stored_file(path: &Path, sha: &str, size: u64) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file()) && matches_file(path, sha, size)
}

fn remove_owned_file(path: &Path) -> std::io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => fs::remove_file(path),
        Ok(_) => Err(std::io::Error::other("Invalid backup file type")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn check_retired_dump(path: &Path, manifest: &Manifest) -> std::io::Result<()> {
    if path.try_exists()?
        && (!fs::symlink_metadata(path)?.is_file()
            || !matches_file(path, &manifest.dump_sha256, manifest.dump_size))
    {
        return Err(std::io::Error::other(
            "Retired backup dump does not match its manifest",
        ));
    }
    Ok(())
}

fn remove_retired(dir: &Path, date: &str, retired: &Path, now_ms: i64) -> std::io::Result<()> {
    let manifest = local_manifest(retired, date)?
        .filter(|manifest| backup_retention::expired(date, manifest.created_at_ms, now_ms))
        .ok_or_else(|| std::io::Error::other("Invalid retired backup manifest"))?;
    let published = dir.join(manifest_name(date));
    let active_stage = published.with_extension("json.part");
    let active = read_manifest(&active_stage, date)
        .filter(|stage| !backup_retention::expired(date, stage.created_at_ms, now_ms));
    if active
        .as_ref()
        .is_some_and(|stage| stage.dump_sha256 == manifest.dump_sha256)
    {
        return remove_owned_file(retired);
    }
    let dump = dir.join(dump_name(date));
    let staged = staged_dump(dir, date, &manifest.dump_sha256);
    check_retired_dump(&staged, &manifest)?;
    if retired == retired_stage(dir, date) {
        // A crash may have left this transfer's complete dump at the final path.
        if !published.try_exists()?
            && fs::symlink_metadata(&dump).is_ok_and(|meta| meta.is_file())
            && matches_file(&dump, &manifest.dump_sha256, manifest.dump_size)
        {
            remove_owned_file(&dump)?;
        }
    } else {
        if published.try_exists()? {
            return Err(std::io::Error::other("Backup is still published"));
        }
        // Legacy Console could replace the canonical dump before creating a
        // stage marker. That orphan's date is its only evidence of age.
        let legacy_orphan_may_expire = backup_retention::expired(date, None, now_ms)
            && !active_stage.try_exists()?
            && !retired_stage(dir, date).try_exists()?
            && !published.with_extension("json.previous").try_exists()?;
        let owned_by_active = active.is_some_and(|stage| {
            fs::symlink_metadata(&dump).is_ok_and(|meta| meta.is_file())
                && matches_file(&dump, &stage.dump_sha256, stage.dump_size)
        });
        if !owned_by_active {
            if !legacy_orphan_may_expire {
                check_retired_dump(&dump, &manifest)?;
            }
            remove_owned_file(&dump)?;
        }
    }
    remove_owned_file(&staged.with_extension("staged.part"))?;
    remove_owned_file(&staged)?;
    remove_owned_file(retired)
}

fn manifest_date(name: &str) -> Option<&str> {
    let (date, extension) = name.strip_prefix("files-")?.split_once('.')?;
    (valid_date(date)
        && matches!(
            extension,
            "json" | "json.part" | "json.expired" | "json.part.expired" | "json.previous"
        ))
    .then_some(date)
}

fn remove_corrupt_legacy_stage(
    dir: &Path,
    date: &str,
    stage: &Path,
    now_ms: i64,
) -> std::io::Result<()> {
    let dump = dir.join(dump_name(date));
    for marker in [dir.join(manifest_name(date)), retired_manifest(dir, date)] {
        if marker.try_exists()? {
            let bytes = fs::read(marker)?;
            let Some(manifest) = parse_manifest(&bytes, date)
                .filter(|manifest| backup_retention::expired(date, manifest.created_at_ms, now_ms))
            else {
                return Ok(());
            };
            if matches_file(&dump, &manifest.dump_sha256, manifest.dump_size) {
                return remove_owned_file(stage);
            }
        }
    }
    // Console legacy moved its canonical dump before writing the stage manifest.
    // Keep the corrupt stage as evidence of that interrupted transfer until its dump is gone.
    remove_owned_file(&dump.with_extension("dump.part"))?;
    remove_owned_file(&dump)?;
    remove_owned_file(stage)
}

fn temporary_manifest_date(name: &str) -> Option<&str> {
    let marker = name.strip_suffix(".tmp")?;
    manifest_date(marker)
        .filter(|_| marker.ends_with(".json.part") || marker.ends_with(".json.previous"))
}

fn dump_date(name: &str) -> Option<&str> {
    let (date, extension) = name.strip_prefix("kemxtri-")?.split_once('.')?;
    (valid_date(date)
        && (matches!(extension, "dump" | "dump.part")
            || extension.split_once('.').is_some_and(|(sha, suffix)| {
                valid_sha(sha)
                    && matches!(
                        suffix,
                        "staged" | "staged.part" | "previous" | "previous.tmp"
                    )
            })))
    .then_some(date)
}

fn prune_expired(dir: &Path, now_ms: i64) -> std::io::Result<BTreeSet<String>> {
    let mut by_date = BTreeMap::<String, Vec<PathBuf>>::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(date) = manifest_date(&name)
            .or_else(|| temporary_manifest_date(&name))
            .or_else(|| dump_date(&name))
        {
            by_date
                .entry(date.to_owned())
                .or_default()
                .push(entry.path());
        }
    }
    let mut blocked = BTreeSet::new();
    for (date, files) in by_date {
        if prune_date(dir, &date, &files, now_ms).is_err() {
            blocked.insert(date);
        }
    }
    Ok(blocked)
}

fn prune_date(dir: &Path, date: &str, files: &[PathBuf], now_ms: i64) -> std::io::Result<()> {
    recover_previous(dir, date, now_ms)?;
    if !backup_retention::date_may_be_expired(date, now_ms) {
        return Ok(());
    }
    let published = dir.join(manifest_name(date));
    let stage = published.with_extension("json.part");
    let retired_stage = retired_stage(dir, date);
    let retired_set = retired_manifest(dir, date);
    let published_manifest = local_manifest(&published, date)?;
    let mut stage_manifest = None;
    let legacy_expired = backup_retention::expired(date, None, now_ms);
    if let Some(bytes) = local_manifest_bytes(&stage)? {
        stage_manifest = parse_manifest(&bytes, date);
        if stage_manifest.is_none() {
            if legacy_expired {
                remove_corrupt_legacy_stage(dir, date, &stage, now_ms)?;
            } else {
                let retired_manifest = local_manifest(&retired_set, date)?;
                let can_retire = published_manifest
                    .as_ref()
                    .or(retired_manifest.as_ref())
                    .is_some_and(|manifest| {
                        backup_retention::expired(date, manifest.created_at_ms, now_ms)
                            && check_retired_dump(&dir.join(dump_name(date)), manifest).is_ok()
                    });
                if !can_retire {
                    return Ok(());
                }
            }
        }
    }
    for (path, retired, manifest) in [
        (&stage, &retired_stage, stage_manifest),
        (&published, &retired_set, published_manifest),
    ] {
        if manifest
            .is_some_and(|manifest| backup_retention::expired(date, manifest.created_at_ms, now_ms))
        {
            if retired.try_exists()? {
                return Err(std::io::Error::other(
                    "Duplicate publication and retirement markers",
                ));
            }
            fs::rename(path, retired)?;
        }
    }
    for retired in [&retired_stage, &retired_set] {
        if retired.try_exists()? {
            remove_retired(dir, date, retired, now_ms)?;
        }
    }
    if legacy_expired {
        let unclaimed = !published.try_exists()?
            && !stage.try_exists()?
            && !published.with_extension("json.previous").try_exists()?;
        for file in files {
            if let Some(name) = file.file_name().and_then(|name| name.to_str())
                && (temporary_manifest_date(name).is_some()
                    || (unclaimed && dump_date(name).is_some()))
            {
                remove_owned_file(file)?;
            }
        }
    }
    Ok(())
}

/// Keeps files in the last complete live listing and in local backup manifests,
/// including a partial pull or a set whose retirement still needs to retry.
fn prune_mirror(dir: &Path, live: &BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut keep = live.clone();
    for entry in entries {
        let Ok(entry) = entry else {
            return;
        };
        let name = entry.file_name();
        let Some(date) = name.to_str().and_then(manifest_date) else {
            continue;
        };
        let Some(manifest) = read_manifest(&entry.path(), date) else {
            return;
        };
        keep.extend(manifest.files.into_iter().map(|file| file.sha256));
    }
    for entry in fs::read_dir(dir.join("files"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name();
        if name.to_str().is_some_and(|name| {
            name.strip_suffix(".kemxtri")
                .or_else(|| name.strip_suffix(".kemxtri.part"))
                .is_some_and(|sha| valid_sha(sha) && !keep.contains(sha))
        }) {
            let _ = remove_owned_file(&entry.path());
        }
    }
}

/// Pulls now (skipped when a pull is already running) and records the result.
pub fn pull(state: &AppState) -> BackupStatus {
    let Ok(_running) = PULLING.try_lock() else {
        return status(state);
    };
    let mut current = saved_status(state);
    current.last_attempt_ms = Some(now_ms());
    match pull_inner(state) {
        Ok(detail) => {
            current.state = "ok".into();
            current.detail = Some(detail);
            current.last_success_ms = current.last_attempt_ms;
        }
        Err(stop) => {
            let (label, detail) = match stop {
                Stop::Offline(detail) => ("offline", Some(detail)),
                Stop::SignedOut => ("signedOut", None),
                Stop::NotOwner => ("notOwner", None),
                Stop::Outdated => ("outdated", None),
                Stop::Failed(detail) => ("failed", Some(detail)),
            };
            current.state = label.into();
            current.detail = detail;
        }
    }
    save(state, &current);
    status(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expires_legacy_sets_on_retry_and_keeps_shared_files() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let kept_sha = "a".repeat(64);
        let stale_sha = "b".repeat(64);
        let old = "2026-06-01";
        let recent = "2026-06-03";
        let dump_sha = hex_of(&Sha256::digest(b"d"));
        for (date, sha) in [(old, &stale_sha), (recent, &kept_sha)] {
            let manifest = json!({
                "dump": dump_name(date),
                "dumpSha256": dump_sha,
                "dumpSize": 1,
                "files": [{ "sha256": sha, "size": 1 }],
            });
            fs::write(dir.join(manifest_name(date)), manifest.to_string()).unwrap();
            fs::write(dir.join(dump_name(date)), b"d").unwrap();
        }
        let files = dir.join("files");
        fs::create_dir(&files).unwrap();
        for sha in [&kept_sha, &stale_sha] {
            fs::write(files.join(format!("{sha}.kemxtri")), b"d").unwrap();
        }
        let blocked = staged_dump(dir, old, &dump_sha).with_extension("staged.part");
        fs::create_dir(&blocked).unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert_eq!(
            prune_expired(dir, now).unwrap(),
            BTreeSet::from([old.into()])
        );
        assert_eq!(dumps_in(dir, now), [recent]);
        assert!(retired_manifest(dir, old).is_file());
        fs::remove_dir(blocked).unwrap();
        assert!(prune_expired(dir, now).unwrap().is_empty());
        assert!(!retired_manifest(dir, old).exists());

        prune_mirror(dir, &BTreeSet::new());
        assert!(files.join(format!("{kept_sha}.kemxtri")).is_file());
        assert!(!files.join(format!("{stale_sha}.kemxtri")).exists());
    }

    #[test]
    fn expires_staged_and_legacy_partial_dumps_without_a_published_set() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let old = "2026-06-01";
        let sha = hex_of(&Sha256::digest(b"d"));
        let stage = dir.join(manifest_name(old)).with_extension("json.part");
        let manifest = json!({
            "dump": dump_name(old), "dumpSha256": sha, "dumpSize": 1, "files": [],
        });
        fs::write(stage, manifest.to_string()).unwrap();
        fs::write(
            staged_dump(dir, old, &sha).with_extension("staged.part"),
            b"",
        )
        .unwrap();
        fs::write(dir.join("files-2026-05-31.json.part"), b"{").unwrap();
        fs::write(dir.join("kemxtri-2026-05-31.dump.part"), b"").unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert!(prune_expired(dir, now).unwrap().is_empty());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn expires_a_corrupt_legacy_replacement_after_the_date_cutoff() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let original = hex_of(&Sha256::digest(b"a"));
        let manifest = json!({
            "dump": dump_name(date), "dumpSha256": original, "dumpSize": 1, "files": [],
        });
        let published = dir.join(manifest_name(date));
        let stage = published.with_extension("json.part");
        let dump = dir.join(dump_name(date));
        fs::write(&published, manifest.to_string()).unwrap();
        fs::write(&stage, b"{").unwrap();
        fs::write(&dump, b"b").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        assert!(prune_expired(dir, cutoff - 1).unwrap().is_empty());
        assert!(stage.is_file());
        assert_eq!(fs::read(dump).unwrap(), b"b");
        assert!(prune_expired(dir, cutoff).unwrap().is_empty());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn expires_a_legacy_replacement_without_a_stage_marker() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let end = backup_retention::creation_ms(date, None).unwrap();
        let original = hex_of(&Sha256::digest(b"a"));
        let manifest = json!({
            "createdAtMs": end - 60_000,
            "dump": dump_name(date), "dumpSha256": original, "dumpSize": 1, "files": [],
        });
        fs::write(dir.join(manifest_name(date)), manifest.to_string()).unwrap();
        let dump = dir.join(dump_name(date));
        fs::write(&dump, b"b").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        assert_eq!(
            prune_expired(dir, cutoff - 1).unwrap(),
            BTreeSet::from([date.into()])
        );
        assert!(retired_manifest(dir, date).is_file());
        assert_eq!(fs::read(&dump).unwrap(), b"b");
        assert!(prune_expired(dir, cutoff).unwrap().is_empty());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn keeps_failed_dates_and_continues_expiring_other_sets() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let [previous_bad, published_bad, stage_bad, healthy] =
            ["2026-06-01", "2026-06-02", "2026-06-03", "2026-06-04"];
        let sha = hex_of(&Sha256::digest(b"d"));
        for date in [previous_bad, published_bad, stage_bad, healthy] {
            let manifest = json!({
                "dump": dump_name(date), "dumpSha256": sha, "dumpSize": 1, "files": [],
            });
            fs::write(dir.join(manifest_name(date)), manifest.to_string()).unwrap();
            fs::write(dir.join(dump_name(date)), b"d").unwrap();
        }
        let previous = dir
            .join(manifest_name(previous_bad))
            .with_extension("json.previous");
        fs::write(&previous, b"{").unwrap();
        let published = dir.join(manifest_name(published_bad));
        fs::rename(&published, published.with_extension("fixture")).unwrap();
        fs::create_dir(&published).unwrap();
        let stage = dir
            .join(manifest_name(stage_bad))
            .with_extension("json.part");
        fs::create_dir(&stage).unwrap();
        let now = backup_retention::creation_ms("2026-07-05", None).unwrap();

        assert_eq!(
            prune_expired(dir, now).unwrap(),
            BTreeSet::from([previous_bad, published_bad, stage_bad].map(str::to_owned))
        );
        for date in [previous_bad, published_bad, stage_bad] {
            assert!(dir.join(manifest_name(date)).exists());
            assert!(dir.join(dump_name(date)).is_file());
        }
        assert!(!dir.join(manifest_name(healthy)).exists());
        assert!(!dir.join(dump_name(healthy)).exists());

        fs::remove_file(previous).unwrap();
        fs::remove_dir(&published).unwrap();
        fs::rename(published.with_extension("fixture"), published).unwrap();
        fs::remove_dir(stage).unwrap();
        assert!(prune_expired(dir, now).unwrap().is_empty());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn expires_only_known_temporary_manifests_at_the_legacy_cutoff() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let old = "2026-06-01";
        let manifest = dir.join(manifest_name(old));
        let unknown = manifest.with_extension("json.tmp");
        let staging = manifest.with_extension("json.part.tmp");
        let previous = manifest.with_extension("json.previous.tmp");
        for path in [&unknown, &staging, &previous] {
            fs::write(path, b"synthetic metadata").unwrap();
        }
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap();

        assert!(prune_expired(dir, cutoff - 1).unwrap().is_empty());
        assert!(staging.is_file() && previous.is_file());
        assert!(prune_expired(dir, cutoff).unwrap().is_empty());
        assert!(!staging.exists() && !previous.exists());
        assert!(unknown.is_file());
    }

    #[test]
    fn status_hides_expired_sets_and_interrupted_mismatched_replacements() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let created = backup_retention::creation_ms(date, None).unwrap() - 60_000;
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap() - 60_000;
        let sha = hex_of(&Sha256::digest(b"d"));
        let manifest = json!({
            "createdAtMs": created,
            "dump": dump_name(date), "dumpSha256": sha, "dumpSize": 1, "files": [],
        });
        let published = dir.join(manifest_name(date));
        let stage = published.with_extension("json.part");
        let dump = dir.join(dump_name(date));
        fs::write(&published, manifest.to_string()).unwrap();
        fs::write(&dump, b"x").unwrap();

        assert!(dumps_in(dir, cutoff - 1).is_empty());
        fs::write(&stage, b"{").unwrap();
        fs::write(&dump, b"d").unwrap();
        assert_eq!(dumps_in(dir, cutoff - 1), [date]);
        assert!(prune_expired(dir, cutoff).unwrap().is_empty());
        assert!(!published.exists() && !dump.exists());
        assert!(stage.is_file());
        assert!(dumps_in(dir, cutoff).is_empty());
    }

    #[test]
    fn retiring_a_published_generation_keeps_a_newer_legacy_transfer_publishable() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let end = backup_retention::creation_ms(date, None).unwrap();
        let published = dir.join(manifest_name(date));
        let stage = published.with_extension("json.part");
        for (marker, bytes, created) in [
            (&published, b"a", end - 120_000),
            (&stage, b"b", end - 60_000),
        ] {
            let manifest = json!({
                "createdAtMs": created, "dump": dump_name(date),
                "dumpSha256": hex_of(&Sha256::digest(bytes)), "dumpSize": 1, "files": [],
            });
            fs::write(marker, manifest.to_string()).unwrap();
        }
        let dump = dir.join(dump_name(date));
        fs::write(&dump, b"b").unwrap();
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap() - 120_000;

        assert!(prune_expired(dir, cutoff).unwrap().is_empty());
        assert!(!published.exists() && !retired_manifest(dir, date).exists());
        assert_eq!(fs::read(&dump).unwrap(), b"b");
        assert!(stage.is_file());
        fs::rename(stage, published).unwrap();
        assert_eq!(dumps_in(dir, cutoff), [date]);
    }

    #[cfg(any(windows, unix))]
    #[test]
    fn status_checksum_is_reused_until_the_dump_version_changes() {
        let temp = tempfile::tempdir().unwrap();
        let dump = temp.path().join("canonical.dump");
        let replacement = temp.path().join("replacement.dump");
        fs::write(&dump, b"a").unwrap();
        let first = check_dump(&dump, 1, None).unwrap();
        assert!(first.version.is_some());
        let reused = check_dump(&dump, 1, Some(&first)).unwrap();
        assert_eq!(first.checked_at, reused.checked_at);

        let modified = fs::metadata(&dump).unwrap().modified().unwrap();
        fs::write(&replacement, b"b").unwrap();
        OpenOptions::new()
            .write(true)
            .open(&replacement)
            .unwrap()
            .set_times(fs::FileTimes::new().set_modified(modified))
            .unwrap();
        fs::rename(replacement, &dump).unwrap();
        let replaced = check_dump(&dump, 1, Some(&first)).unwrap();
        assert!(first.version != replaced.version);
        assert_eq!(replaced.sha256, hex_of(&Sha256::digest(b"b")));

        let elapsed = DumpCheck {
            checked_at: Instant::now() - EVERY,
            ..replaced.clone()
        };
        let refreshed = check_dump(&dump, 1, Some(&elapsed)).unwrap();
        assert!(refreshed.checked_at > elapsed.checked_at);
    }

    #[test]
    fn expires_different_published_and_staged_generations_on_the_same_date() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let original = hex_of(&Sha256::digest(b"a"));
        let replacement = hex_of(&Sha256::digest(b"b"));
        let marker = dir.join(manifest_name(date));
        for (path, sha) in [
            (&marker, &original),
            (&marker.with_extension("json.part"), &replacement),
        ] {
            let manifest = json!({
                "dump": dump_name(date), "dumpSha256": sha, "dumpSize": 1, "files": [],
            });
            fs::write(path, manifest.to_string()).unwrap();
        }
        fs::write(dir.join(dump_name(date)), b"a").unwrap();
        fs::write(
            staged_dump(dir, date, &replacement).with_extension("staged.part"),
            b"",
        )
        .unwrap();
        let now = backup_retention::creation_ms("2026-07-02", None).unwrap();

        assert!(prune_expired(dir, now).unwrap().is_empty());
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }

    #[test]
    fn inventory_checksum_detects_a_reference_missing_between_pages() {
        let earlier = StoredFile {
            sha256: "a".repeat(64),
            size: 1,
        };
        let later = StoredFile {
            sha256: "b".repeat(64),
            size: 2,
        };
        let digest = inventory_checksum(&[
            earlier,
            StoredFile {
                sha256: later.sha256.clone(),
                size: 2,
            },
        ]);
        assert_ne!(inventory_checksum(&[later]), digest);
    }

    #[test]
    fn current_server_must_match_the_confirmed_mirror_inventory() {
        let temp = tempfile::tempdir().unwrap();
        let state = AppState {
            data_dir: temp.path().to_path_buf(),
            keychain_id: "fixture".into(),
            default_server_url: "http://current.localhost/",
        };
        let dir = folder(&state);
        fs::create_dir_all(dir.join("files")).unwrap();
        let sha = hex_of(&Sha256::digest(b"d"));
        let mirror = dir.join("files").join(format!("{sha}.kemxtri"));
        fs::write(&mirror, b"d").unwrap();

        prune_current_mirror(&state, "http://previous.localhost", &dir, &BTreeSet::new());
        assert!(mirror.is_file());
        prune_current_mirror(&state, "http://current.localhost", &dir, &BTreeSet::new());
        assert!(!mirror.exists());
    }

    #[test]
    fn repairs_an_interrupted_replacement_without_losing_the_old_set() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let original = hex_of(&Sha256::digest(b"a"));
        let replacement = hex_of(&Sha256::digest(b"b"));
        let manifest = json!({
            "dump": dump_name(date), "dumpSha256": original, "dumpSize": 1, "files": [],
        });
        let published = dir.join(manifest_name(date));
        let dump = dir.join(dump_name(date));
        fs::write(&published, manifest.to_string()).unwrap();
        fs::write(&dump, b"a").unwrap();
        preserve_previous(dir, date).unwrap();
        assert!(published.is_file());
        let staged = staged_dump(dir, date, &replacement);
        let stage_manifest = json!({
            "dump": dump_name(date), "dumpSha256": replacement, "dumpSize": 1, "files": [],
        });
        fs::write(
            published.with_extension("json.part"),
            stage_manifest.to_string(),
        )
        .unwrap();
        fs::write(&staged, b"b").unwrap();
        fs::rename(&staged, &dump).unwrap();

        recover_previous(
            dir,
            date,
            backup_retention::creation_ms(date, None).unwrap(),
        )
        .unwrap();
        assert_eq!(fs::read(dump).unwrap(), b"a");
        assert_eq!(fs::read(staged).unwrap(), b"b");
        assert_eq!(
            read_manifest(&published, date).unwrap().dump_sha256,
            original
        );
        assert!(!published.with_extension("json.previous").exists());
    }

    #[test]
    fn recovery_publishes_a_verified_replacement_offline_after_rollback_expiry() {
        for after_dump_promotion in [false, true] {
            assert_offline_replacement_is_published(after_dump_promotion);
        }
    }

    fn assert_offline_replacement_is_published(after_dump_promotion: bool) {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let date = "2026-06-01";
        let end = backup_retention::creation_ms(date, None).unwrap();
        let published = dir.join(manifest_name(date));
        let stage = published.with_extension("json.part");
        let bundle = b"synthetic bundle";
        let sha = hex_of(&Sha256::digest(bundle));
        let files = dir.join("files");
        fs::create_dir(&files).unwrap();
        fs::write(files.join(format!("{sha}.kemxtri")), bundle).unwrap();
        for (path, bytes, created) in [
            (&published, b"a", end - 120_000),
            (&stage, b"b", end - 60_000),
        ] {
            let mut manifest = json!({
                "createdAtMs": created, "dump": dump_name(date),
                "dumpSha256": hex_of(&Sha256::digest(bytes)), "dumpSize": 1, "files": [],
            });
            if path == &stage {
                manifest["files"] = json!([{ "sha256": sha, "size": bundle.len() }]);
            }
            fs::write(path, manifest.to_string()).unwrap();
        }
        let dump = dir.join(dump_name(date));
        fs::write(&dump, b"a").unwrap();
        preserve_previous(dir, date).unwrap();
        let replacement = staged_dump(dir, date, &hex_of(&Sha256::digest(b"b")));
        fs::write(&replacement, b"b").unwrap();
        if after_dump_promotion {
            fs::rename(&replacement, &dump).unwrap();
        }
        let cutoff = backup_retention::creation_ms("2026-07-01", None).unwrap() - 120_000;

        assert!(prune_expired(dir, cutoff).unwrap().is_empty());
        assert!(!stage.exists());
        assert_eq!(fs::read(&dump).unwrap(), b"b");
        assert!(published.is_file() && !published.with_extension("json.previous").exists());
        assert_eq!(dumps_in(dir, cutoff), [date]);
    }
}
