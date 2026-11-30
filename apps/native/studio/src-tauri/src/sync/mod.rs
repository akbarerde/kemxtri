//! Studio's sync with `kemxtri-server`: a background loop that sends the
//! outbox in order, with a backoff while the server can't be reached.
//!
//! The loop follows the organizer sync's design: one worker at a time (a
//! mutex), a wake when something was queued (debounced), a 30 s interval,
//! and a backoff that grows to 10 min while the server is down. A manual
//! "Sync now" or Retry skips the backoff.
//!
//! What a refusal does: the server refusing an item itself (422, or a 409
//! that is not a lock conflict) marks it failed; the Studio footer shows it
//! with Retry and Discard. Later items about the same wristband (or project)
//! wait behind it, while items about others keep going. A connection problem
//! stops the whole pass and is tried again after the backoff.

pub mod outbox;
pub mod projects;

use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use kemxtri_kernel::clock::{Clock, SystemClock};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::error::CommandError;
use crate::server_link::{self, Failure, Link};
use crate::startup;
use crate::state::AppState;

/// Time between two passes while all is well.
const INTERVAL: Duration = Duration::from_secs(30);
/// Where the backoff starts, and where it stops growing.
const BACKOFF_START: Duration = Duration::from_secs(15);
const BACKOFF_MAX: Duration = Duration::from_secs(600);
/// A change waits this long, so a burst is sent in one pass.
const DEBOUNCE: Duration = Duration::from_millis(800);

#[derive(Default)]
struct Wake {
    requested: bool,
    /// Skip the backoff (Sync now, Retry, a check-in).
    forced: bool,
}

static WAKE: (Mutex<Wake>, Condvar) = (
    Mutex::new(Wake {
        requested: false,
        forced: false,
    }),
    Condvar::new(),
);
/// One pass at a time, whoever starts it.
static WORKER: Mutex<()> = Mutex::new(());
static STATUS: Mutex<Status> = Mutex::new(Status {
    checked: false,
    online: false,
    signed_in: true,
    last_sync_ms: None,
});
static STARTED: OnceLock<()> = OnceLock::new();
/// When held projects were last checked in by the loop.
static LAST_CHECK_IN: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Clone, Copy)]
struct Status {
    /// The loop has tried the server at least once.
    checked: bool,
    online: bool,
    signed_in: bool,
    last_sync_ms: Option<i64>,
}

fn status() -> MutexGuard<'static, Status> {
    STATUS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Something was queued: send it soon (not while the backoff runs).
pub fn wake() {
    let mut wake = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
    wake.requested = true;
    WAKE.1.notify_one();
}

/// Send now, whatever the backoff says.
pub fn wake_now() {
    let mut wake = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
    wake.requested = true;
    wake.forced = true;
    WAKE.1.notify_one();
}

/// Whether the last look at the server found it (and this PC signed in).
pub fn is_online() -> bool {
    let status = status();
    status.online && status.signed_in
}

/// The time the backoff waits after `failures` failed passes in a row.
fn backoff(failures: u32) -> Duration {
    let steps = failures.saturating_sub(1).min(16);
    BACKOFF_START.saturating_mul(1 << steps).min(BACKOFF_MAX)
}

/// Waits for a wake or the end of `wait`; `Some(forced)` when woken.
fn wait_for_wake(wait: Duration) -> Option<bool> {
    let mut wake = WAKE.0.lock().unwrap_or_else(|e| e.into_inner());
    if !wake.requested {
        wake = WAKE
            .1
            .wait_timeout(wake, wait)
            .unwrap_or_else(|e| e.into_inner())
            .0;
    }
    if wake.requested {
        let forced = wake.forced;
        wake.requested = false;
        wake.forced = false;
        Some(forced)
    } else {
        None
    }
}

/// Starts the loop (once). Runs cut off by the last close give their sheets
/// back, and every fact is queued again, as the server may have missed some.
pub fn start(app: AppHandle) {
    if STARTED.set(()).is_err() {
        return;
    }
    {
        let state = app.state::<AppState>();
        server_link::import_old_queue(&state);
        server_link::return_unfinished_runs(&state);
        let queued = state.lock_db().and_then(|conn| {
            let tx = conn.unchecked_transaction().map_err(CommandError::from)?;
            projects::adopt_local(&tx)?;
            server_link::sync_everything(&tx)?;
            tx.commit().map_err(CommandError::from)?;
            Ok(())
        });
        if let Err(error) = queued {
            startup::log(&format!("Couldn't queue the facts at start: {error}"));
        }
    }
    std::thread::spawn(move || {
        let mut failures = 0_u32;
        let mut hold_until = Instant::now();
        let mut wait = Duration::ZERO;
        loop {
            match wait_for_wake(wait) {
                Some(false) if Instant::now() < hold_until => {
                    wait = hold_until - Instant::now();
                    continue;
                }
                Some(_) => std::thread::sleep(DEBOUNCE),
                None => {}
            }
            let passed = pass(&app);
            if passed {
                failures = 0;
                hold_until = Instant::now();
                wait = INTERVAL;
            } else {
                failures += 1;
                wait = backoff(failures);
                hold_until = Instant::now() + wait;
            }
        }
    });
}

/// One pass: look for the server, then send the outbox. `false`: the server
/// could not be reached (the backoff applies).
pub fn pass(app: &AppHandle) -> bool {
    let _worker = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    let state = app.state::<AppState>();
    let Ok(link) = Link::open(&state) else {
        // Signed out: nothing to send, nothing to back off from.
        let mut status = status();
        status.checked = true;
        status.signed_in = false;
        return true;
    };
    if !link.reachable() {
        let mut status = status();
        status.checked = true;
        status.online = false;
        status.signed_in = true;
        return false;
    }
    {
        let mut status = status();
        status.checked = true;
        status.online = true;
        status.signed_in = true;
    }
    match drain(&state, &link) {
        Ok(()) => {
            status().last_sync_ms = Some(SystemClock.now_unix_ms());
            if let Err(error) = refresh_reserved(&state, &link) {
                startup::log(&format!("Couldn't refresh the reserved sheets: {error}"));
            }
            // Every few minutes, what changed in the projects held here goes
            // to the server too.
            let due = {
                let mut last = LAST_CHECK_IN.lock().unwrap_or_else(|e| e.into_inner());
                let due = last.is_none_or(|at| at.elapsed() >= projects::AUTO_CHECK_IN);
                if due {
                    *last = Some(Instant::now());
                }
                due
            };
            if due {
                projects::check_in_all(&state, None);
            }
            true
        }
        Err(error) => {
            startup::log(&format!("Couldn't send to the server: {error}"));
            status().online = false;
            false
        }
    }
}

/// Sends every pending item in order. A refusal fails that item only; a
/// failure of the connection stops the pass.
fn drain(state: &AppState, link: &Link) -> Result<(), CommandError> {
    let (items, mut blocked) = {
        let conn = state.lock_db()?;
        (outbox::pending(&conn)?, outbox::blocked_scopes(&conn)?)
    };
    for item in items {
        if blocked.contains(&item.scope) {
            continue;
        }
        let Some(command) = server_link::request_of(&item) else {
            let conn = state.lock_db()?;
            outbox::refused(&conn, item.id, "Unknown item")?;
            blocked.insert(item.scope);
            continue;
        };
        let key = item.request_key();
        // The item may have been dropped since the list was read (a cancel,
        // an offline run undone): then it is not sent.
        let (_in_flight, body) = {
            let conn = state.lock_db()?;
            let Some(in_flight) = outbox::claim(&conn, item.id)? else {
                continue;
            };
            let body = if item.kind == outbox::CODES_RETIRE {
                outbox::retirement_body(&conn, &item)?
            } else {
                item.body.clone()
            };
            (in_flight, body)
        };
        // No database lock is held while the item is on its way.
        match link.attempt(command, body, Some(&key)) {
            Ok(_) => {
                let conn = state.lock_db()?;
                outbox::sent(&conn, item.id)?;
                // The server took these sheets: they are no longer reserved,
                // even before the next refresh says so.
                if item.kind == outbox::PRODUCTION_EVENT
                    && let Some(sheets) = item.body["sheets"].as_i64()
                {
                    server_link::spend_reserved(&conn, &item.scope, sheets)?;
                }
            }
            Err(Failure::Refused(error)) => {
                startup::log(&format!("The server refused {command}: {error}"));
                let conn = state.lock_db()?;
                outbox::refused(&conn, item.id, &server_link::error_key(&error))?;
                blocked.insert(item.scope);
            }
            Err(Failure::Locked(error)) => {
                let conn = state.lock_db()?;
                outbox::attempted(&conn, item.id, &server_link::error_key(&error))?;
                blocked.insert(item.scope);
            }
            Err(Failure::Retry(error)) => {
                let conn = state.lock_db()?;
                outbox::attempted(&conn, item.id, &server_link::error_key(&error))?;
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Asks the server how many sheets it reserves for each wristband and keeps
/// the answer: it is what Generate may use while offline.
fn refresh_reserved(state: &AppState, link: &Link) -> Result<(), CommandError> {
    let ids: Vec<String> = {
        let conn = state.lock_db()?;
        kemxtri_projects::Projects::new(&conn, &SystemClock)
            .list_wristbands(None)?
            .into_iter()
            .map(|wristband| wristband.id)
            .collect()
    };
    if ids.is_empty() {
        return Ok(());
    }
    let reply = link.call(
        "studio_reservations",
        serde_json::json!({ "wristbandIds": ids }),
        None,
    )?;
    let now = SystemClock.now_unix_ms();
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM sync_reserved", [])?;
    for found in reply.as_array().map(Vec::as_slice).unwrap_or_default() {
        tx.execute(
            "INSERT OR REPLACE INTO sync_reserved (wristband_id, material, sheets, tracked, synced_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                found["wristbandId"].as_str().unwrap_or_default(),
                found["material"].as_str().unwrap_or_default(),
                found["sheets"].as_i64().unwrap_or_default(),
                found["tracked"].as_bool().unwrap_or(true),
                now
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

// ---- what the footer shows ---------------------------------------------

/// An item the server refused, shown with Retry and Discard.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct FailedItemDto {
    pub id: f64,
    /// What it was about: `projectFacts`, `wristbandFacts`, …
    pub kind: String,
    /// The wristband or project it is about, by name when known.
    pub label: String,
    /// The server's reason, in English.
    pub error: String,
    pub created_at_ms: f64,
}

#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatusDto {
    /// The server was reachable at the last look.
    pub online: bool,
    /// The loop has looked at the server at least once.
    pub checked: bool,
    pub signed_in: bool,
    /// Items waiting to be sent.
    pub pending: u32,
    pub failed: Vec<FailedItemDto>,
    pub last_sync_ms: Option<f64>,
}

pub fn status_dto(state: &AppState) -> Result<SyncStatusDto, CommandError> {
    let (pending, failed) = {
        let conn = state.lock_db()?;
        let (pending, _) = outbox::counts(&conn)?;
        let failed = outbox::failed(&conn)?
            .into_iter()
            .map(|item| FailedItemDto {
                id: item.id as f64,
                label: item
                    .body
                    .get("name")
                    .and_then(|name| name.as_str())
                    .map_or_else(|| item.scope.clone(), str::to_owned),
                kind: item.kind,
                error: item.last_error.unwrap_or_default(),
                created_at_ms: item.created_at_ms as f64,
            })
            .collect();
        (pending, failed)
    };
    let status = *status();
    Ok(SyncStatusDto {
        online: status.online,
        checked: status.checked,
        signed_in: status.signed_in,
        pending,
        failed,
        last_sync_ms: status.last_sync_ms.map(|ms| ms as f64),
    })
}

/// Puts a failed item back in line.
pub fn retry(state: &AppState, id: i64) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    outbox::retry(&conn, id)?;
    drop(conn);
    wake_now();
    Ok(())
}

/// Drops a failed item. What it was about is sent again with the wristband's
/// or project's next change, and at the next start.
pub fn discard(state: &AppState, id: i64) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    outbox::discard(&conn, id)?;
    drop(conn);
    wake_now();
    Ok(())
}

// ---- this PC's own state across a restore ------------------------------

/// The tables that hold this PC's own sync state.
const OWN_TABLES: [&str; 4] = [
    "sync_projects",
    "sync_outbox",
    "sync_reserved",
    "sync_pending_takes",
];

type OwnRows = Vec<Vec<rusqlite::types::Value>>;

/// The sync state of this PC, read before a restore replaces the database.
pub struct Kept(Vec<(&'static str, Vec<String>, OwnRows)>);

pub fn keep(conn: &rusqlite::Connection) -> Result<Kept, CommandError> {
    let mut kept = Vec::new();
    for table in OWN_TABLES {
        let mut statement = conn.prepare(&format!("SELECT * FROM {table}"))?;
        let columns: Vec<String> = statement.column_names().map(str::to_owned).collect();
        let rows = statement
            .query_map([], |row| {
                (0..columns.len())
                    .map(|index| row.get::<_, rusqlite::types::Value>(index))
                    .collect()
            })?
            .collect::<Result<OwnRows, _>>()?;
        kept.push((table, columns, rows));
    }
    Ok(Kept(kept))
}

/// Puts the sync state back in the restored database, in place of the
/// backup's own.
pub fn put_back(conn: &rusqlite::Connection, kept: Kept) -> Result<(), CommandError> {
    let tx = conn.unchecked_transaction()?;
    for (table, columns, rows) in kept.0 {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
        let list = columns.join(", ");
        let marks = vec!["?"; columns.len()].join(", ");
        let mut insert = tx.prepare(&format!("INSERT INTO {table} ({list}) VALUES ({marks})"))?;
        for row in rows {
            insert.execute(rusqlite::params_from_iter(row))?;
        }
    }
    tx.commit()?;
    Ok(())
}
