//! Startup support: the data folder, the log file, and the error dialog
//! shown when the app cannot start.
//!
//! Release builds have no console, so anything that goes wrong is written to
//! `logs\kemxtri.log` in the data folder; a failed start also shows a native
//! dialog before the app exits.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use time::OffsetDateTime;

/// Replaces the data folder (for tests and support).
pub const DATA_DIR_ENV: &str = "KEMXTRI_DATA_DIR";
/// The log file's name inside `logs\`.
pub const LOG_FILE: &str = "kemxtri.log";
/// The previous log, kept once the current one passes [`LOG_LIMIT_BYTES`].
pub const OLD_LOG_FILE: &str = "kemxtri.old.log";
/// The log is moved aside once it grows past this size.
pub const LOG_LIMIT_BYTES: u64 = 1024 * 1024;

/// Held for the whole run: one app per data folder.
pub const LOCK_FILE: &str = "kemxtri.lock";

static LOG_DIR: OnceLock<PathBuf> = OnceLock::new();
static INSTANCE: OnceLock<File> = OnceLock::new();
static LOG_LOCK: Mutex<()> = Mutex::new(());

/// The name of this app's keychain entry (`KEMXTRI Studio`).
pub const APP_ID: &str = "Studio";

/// The data folder, and whether `KEMXTRI_DATA_DIR` replaced the normal one:
/// `%APPDATA%\KEMXTRI Studio`. (`%APPDATA%\KEMXTRI` belongs to the old
/// one-PC app, and this app never opens it.)
pub fn data_dir() -> Option<(PathBuf, bool)> {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    set(DATA_DIR_ENV)
        .map(|dir| (PathBuf::from(dir), true))
        .or_else(|| set("APPDATA").map(|dir| (PathBuf::from(dir).join("KEMXTRI Studio"), false)))
}

/// The outcome of taking the data folder for this process.
pub enum Claim {
    /// This process holds the lock.
    Held,
    /// Another Studio instance holds it: hand over without touching data.
    HeldByOther,
    /// The lock could not be taken or created: fail closed instead of
    /// running data-tree maintenance alongside the holder.
    Failed(String),
}

/// Takes the data folder for this process. `HeldByOther` when another
/// Studio already holds it; `Failed` when the lock file cannot be
/// created/opened or locking errors — never proceeds on lock failure.
pub fn claim_instance(data_dir: &Path) -> Claim {
    let file = fs::create_dir_all(data_dir).and_then(|()| {
        OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(data_dir.join(LOCK_FILE))
    });
    let file = match file {
        Ok(file) => file,
        Err(error) => return Claim::Failed(error.to_string()),
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = INSTANCE.set(file);
            Claim::Held
        }
        Err(TryLockError::WouldBlock) => Claim::HeldByOther,
        Err(TryLockError::Error(error)) => Claim::Failed(error.to_string()),
    }
}

/// Points the log at `data_dir\logs`. Only the first call counts.
pub fn init_log(data_dir: &Path) {
    let _ = LOG_DIR.set(data_dir.join("logs"));
}

/// The log file, once [`init_log`] has run.
pub fn log_path() -> Option<PathBuf> {
    LOG_DIR.get().map(|dir| dir.join(LOG_FILE))
}

/// Appends a timestamped line to the log. Failures to write are ignored:
/// logging must never stop the app.
pub fn log(line: &str) {
    let Some(dir) = LOG_DIR.get() else {
        return;
    };
    let _guard = LOG_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _ = append(dir, line);
}

fn append(dir: &Path, line: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join(LOG_FILE);
    if fs::metadata(&path).is_ok_and(|meta| meta.len() > LOG_LIMIT_BYTES) {
        fs::rename(&path, dir.join(OLD_LOG_FILE))?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{} {}", timestamp(local_now()), sanitize(line))
}

/// One log record per line: CR/LF from interpolated values (project names,
/// manifest fields, stored keys) are escaped so they cannot forge entries.
fn sanitize(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for ch in line.chars() {
        match ch {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() && c != '\t' => out.push('?'),
            c => out.push(c),
        }
    }
    out
}

/// Logs every panic (with a backtrace) before the default handling.
pub fn install_panic_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        log(&format!("Panic: {info}\n{backtrace}"));
        default(info);
    }));
}

/// Logs `reason`, tells the user in a native dialog, and exits.
pub fn fail(reason: &str) -> ! {
    log(&format!("Startup failed: {reason}"));
    let details = log_path()
        .map(|path| format!("\n\nDetails: {}", path.display()))
        .unwrap_or_default();
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("KEMXTRI Studio")
        .set_description(format!(
            "KEMXTRI Studio couldn't start. {}{details}",
            sentence(reason)
        ))
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    std::process::exit(1)
}

/// The current local time; UTC when Windows cannot report the offset.
pub fn local_now() -> OffsetDateTime {
    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc())
}

/// `2026-11-24 09:05:03 +07:00`.
fn timestamp(at: OffsetDateTime) -> String {
    let offset = at.offset();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}{:02}:{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second(),
        if offset.is_negative() { '-' } else { '+' },
        offset.whole_hours().unsigned_abs(),
        offset.minutes_past_hour().unsigned_abs(),
    )
}

/// Starts `text` with a capital and ends it with a full stop.
fn sentence(text: &str) -> String {
    let text = text.trim();
    let mut chars = text.chars();
    let mut out: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => return String::new(),
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}
