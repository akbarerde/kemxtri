//! The Owner's copy of the server's backups.
//!
//! An Owner's Console pulls the newest nightly backup (the database dump and
//! the list of files) and mirrors the server's file store by SHA-256 into
//! `%APPDATA%\KEMXTRI Console\server-backups\`. It runs every six hours and
//! on "Pull now", for an Owner session only (a Staff session just learns it
//! is not an Owner).
//!
//! A PC that was offline for a week fetches only the newest dump, not one per
//! night, plus the files it does not have yet. The last 14 dumps are kept.
//!
//! Every download is cut into ranges of [`CHUNK`] bytes, each its own request
//! with a timeout on each read. A stalled line therefore fails within a minute and
//! resumes where it stopped, while a slow but moving transfer is never cut by
//! a total time limit.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use kemxtri_desktop_session as session;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::state::AppState;

/// The API version this app speaks (see `@workspace/session`).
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
/// Dumps (and their file lists) kept on this PC.
const KEPT: usize = 14;

static PULLING: Mutex<()> = Mutex::new(());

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
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}

pub fn status(state: &AppState) -> BackupStatus {
    let dir = folder(state);
    let mut status: BackupStatus = fs::read(dir.join("status.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    if status.state.is_empty() {
        status.state = "never".into();
    }
    status.folder = dir.display().to_string();
    // The folder is the truth about what is held.
    let dumps = dumps_in(&dir);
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

/// Dates of the dumps in `dir`, oldest first.
fn dumps_in(dir: &Path) -> Vec<String> {
    let mut dates: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let date = name.strip_prefix("kemxtri-")?.strip_suffix(".dump")?;
            (valid_date(date) && dir.join(manifest_name(date)).is_file()).then(|| date.to_owned())
        })
        .collect();
    dates.sort();
    dates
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
    let mut file = File::open(path)?;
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
    dump: String,
    dump_sha256: String,
    dump_size: u64,
    files: Vec<StoredFile>,
}

fn matches_file(path: &Path, sha: &str, size: u64) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() == size)
        && sha256_of(path).is_ok_and(|(digest, _)| digest == sha)
}

/// One pull: the newest dump, the missing files, then the pruning.
fn pull_inner(state: &AppState) -> Result<String, Stop> {
    let link = Link::open(state)?;
    let info = link.rpc("app_info", json!({}))?;
    if info["apiVersion"].as_u64() != Some(API_VERSION) {
        return Err(Stop::Outdated);
    }
    let dir = folder(state);
    fs::create_dir_all(dir.join("files")).map_err(|e| Stop::Failed(e.to_string()))?;
    let listed = link.rpc("backups_list", json!({}))?;
    let invalid = || Stop::Failed("Invalid backup metadata from the server.".into());
    let Some(newest) = listed.as_array().ok_or_else(invalid)?.first() else {
        return Ok("The server has no backup yet.".into());
    };
    let date = newest["date"]
        .as_str()
        .filter(|d| valid_date(d))
        .ok_or_else(invalid)?;
    let dump = dir.join(dump_name(date));
    let sha = newest["dumpSha256"]
        .as_str()
        .filter(|s| valid_sha(s))
        .ok_or_else(invalid)?;
    let size = newest["dumpSize"].as_u64().ok_or_else(invalid)?;
    if !matches_file(&dump, sha, size) {
        link.download(
            &format!("/api/v1/backups/{}", dump_name(date)),
            &dump,
            size,
            sha,
        )?;
    }
    let manifest = dir.join(manifest_name(date));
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
        let part = manifest.with_extension("json.part");
        fs::write(&part, text).map_err(|e| Stop::Failed(e.to_string()))?;
        checked
    };

    // The dump can refer to a version already evicted from the live Studio store.
    let mut live: BTreeSet<String> = BTreeSet::new();
    let mut after = Value::Null;
    let mut fetched = 0;
    let mut mirror = |file: StoredFile| -> Result<(), Stop> {
        let sha = file.sha256;
        if !valid_sha(&sha) {
            return Err(invalid());
        }
        if live.insert(sha.clone()) {
            let target = dir.join("files").join(format!("{sha}.kemxtri"));
            if !matches_file(&target, &sha, file.size) {
                link.download(&format!("/api/v1/files/{sha}"), &target, file.size, &sha)?;
                fetched += 1;
            }
        }
        Ok(())
    };
    for file in snapshot.files {
        mirror(file)?;
    }
    if publish {
        fs::rename(manifest.with_extension("json.part"), &manifest)
            .map_err(|e| Stop::Failed(e.to_string()))?;
    }
    loop {
        let page = link.rpc("files_since", json!({ "after": after }))?;
        let files: Vec<StoredFile> =
            serde_json::from_value(page["files"].clone()).map_err(|_| invalid())?;
        for file in files {
            mirror(file)?;
        }
        match page["next"].as_str() {
            Some(next) if valid_sha(next) && after.as_str().is_none_or(|prev| prev < next) => {
                after = Value::String(next.to_owned())
            }
            Some(_) => return Err(invalid()),
            None => break,
        }
    }

    prune(&dir, &live);
    Ok(format!(
        "Backup {date} ({} bytes); {fetched} new file(s).",
        size
    ))
}

/// Keeps [`KEPT`] dumps, and the mirrored files the server still holds or a
/// kept dump's file list names. A listing that came back empty never wipes
/// the mirror.
fn prune(dir: &Path, live: &BTreeSet<String>) {
    let dates = dumps_in(dir);
    if dates.len() > KEPT {
        for date in &dates[..dates.len() - KEPT] {
            let _ = fs::remove_file(dir.join(dump_name(date)));
            let _ = fs::remove_file(dir.join(manifest_name(date)));
        }
    }
    if live.is_empty() {
        return;
    }
    let mut keep = live.clone();
    for date in dumps_in(dir) {
        let Some(manifest) = fs::read(dir.join(manifest_name(&date)))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
        else {
            return;
        };
        keep.extend(manifest.files.into_iter().map(|file| file.sha256));
    }
    for entry in fs::read_dir(dir.join("files"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let stale = name
            .strip_suffix(".kemxtri")
            .is_some_and(|sha| !keep.contains(sha));
        if stale {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Pulls now (skipped when a pull is already running) and records the result.
pub fn pull(state: &AppState) -> BackupStatus {
    let Ok(_running) = PULLING.try_lock() else {
        return status(state);
    };
    let mut current = status(state);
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
