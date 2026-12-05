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
pub(crate) mod registrations;

use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_kernel::message::Message;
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
    if let Err(error) = prepare_startup(&app.state::<AppState>()) {
        startup::log(&format!("Couldn't queue the facts at start: {error}"));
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

fn prepare_startup(state: &AppState) -> Result<(), CommandError> {
    server_link::import_old_queue(state);
    server_link::recover_publications(state);
    server_link::return_unfinished_runs(state);
    let conn = state.lock_db()?;
    registrations::transfer(&state.data_dir, &conn)?;
    let tx = conn.unchecked_transaction()?;
    projects::adopt_local(&tx)?;
    server_link::sync_everything(&tx)?;
    tx.commit()?;
    Ok(())
}

/// One pass: look for the server, then send the outbox. `false`: the server
/// could not be reached (the backoff applies).
pub fn pass(app: &AppHandle) -> bool {
    let _worker = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    let state = app.state::<AppState>();
    server_link::recover_publications(&state);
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
    match drain(&state, &link, None) {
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
fn drain(
    state: &AppState,
    link: &Link,
    scopes: Option<&std::collections::BTreeSet<String>>,
) -> Result<(), CommandError> {
    let (items, (mut blocked, mut blocked_registrations)) = {
        let conn = state.lock_db()?;
        registrations::transfer(&state.data_dir, &conn)?;
        (outbox::pending(&conn)?, outbox::blocked_scopes(&conn)?)
    };
    for item in items {
        let registration_cleanup = item.registration_cleanup();
        if (if registration_cleanup {
            blocked_registrations.contains(&item.scope)
        } else {
            blocked.contains(&item.scope)
        }) || scopes.is_some_and(|scopes| !scopes.contains(&item.scope))
        {
            continue;
        }
        let recovering = item.kind == outbox::REGISTRATION_RECOVERY;
        let command = if recovering {
            Some("registration receipt recovery")
        } else {
            server_link::request_of(&item)
        };
        let Some(command) = command else {
            let conn = state.lock_db()?;
            outbox::refused(&conn, item.id, "Unknown item")?;
            blocked.insert(item.scope);
            continue;
        };
        let key = item.request_key();
        // The item may have been dropped since the list was read (a cancel,
        // an offline run undone): then it is not sent.
        let (_in_flight, body, checkpoint) = {
            let conn = state.lock_db()?;
            let Some(in_flight) = claim_before_send(&conn, &state.data_dir, &item)? else {
                continue;
            };
            let mut body = if item.kind == outbox::CODES_RETIRE {
                let Some(body) = outbox::retirement_body(&conn, &item)? else {
                    continue;
                };
                body
            } else {
                item.body.clone()
            };
            if !recovering {
                outbox::strip_local_fields(&mut body);
            }
            let checkpoint = if item.kind == outbox::WRISTBAND_FACTS && !item.legacy() {
                server_link::reservation_checkpoint(&conn, &item.scope, &body)?
            } else {
                None
            };
            (in_flight, body, checkpoint)
        };
        // No database lock is held while the item is on its way.
        let sent = if recovering {
            server_link::recover_registration(link, &body)
        } else if item.kind == outbox::CODES_RETIRE && item.legacy() && body["reviewOnly"] == true {
            link.legacy_retirement_replay(body, &key)
        } else if let Some(origin) = item.body.get("registrationOrigin") {
            link.guard_registration_origin(origin)
                .and_then(|()| link.attempt(command, body, Some(&key)))
        } else {
            link.attempt(command, body, Some(&key))
        };
        match sent {
            Ok(reply) => {
                let conn = state.lock_db()?;
                if recovering {
                    outbox::finish_registration_recovery(&conn, &item, &reply)?;
                    // The recovery updated receipt payloads after this pass
                    // read them. Send those and later items on the next pass.
                    wake_now();
                    return Ok(());
                }
                if item.kind == outbox::PRODUCTION_EVENT {
                    server_link::finish_production_event(&conn, &item)?;
                } else if let Some(checkpoint) = checkpoint {
                    server_link::finish_wristband_facts(&conn, &item, &checkpoint)?;
                } else if item.kind == outbox::PRODUCTION_RETURN
                    && let Some(run) = item.body["runKey"].as_str()
                {
                    outbox::finish_production_return(&conn, item.id, run)?;
                } else {
                    outbox::sent(&conn, item.id)?;
                }
            }
            Err(Failure::Refused(error)) => {
                startup::log(&format!("The server refused {command}: {error}"));
                let conn = state.lock_db()?;
                outbox::refused(&conn, item.id, &server_link::error_key(&error))?;
                if registration_cleanup {
                    blocked_registrations.insert(item.scope.clone());
                }
                blocked.insert(item.scope);
            }
            Err(Failure::Locked(error)) => {
                let conn = state.lock_db()?;
                outbox::attempted(&conn, item.id, &server_link::error_key(&error))?;
                if registration_cleanup {
                    blocked_registrations.insert(item.scope.clone());
                }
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

fn claim_before_send(
    conn: &rusqlite::Connection,
    data_dir: &std::path::Path,
    item: &outbox::Item,
) -> Result<Option<outbox::InFlight>, CommandError> {
    if item.kind == outbox::WRISTBAND_FACTS {
        registrations::transfer(data_dir, conn)?;
        if outbox::registration_cleanup_pending(conn, &item.scope)? {
            return Ok(None);
        }
    }
    let claimed = outbox::claim(conn, item)?;
    if claimed.is_some()
        && matches!(
            item.kind.as_str(),
            outbox::PRODUCTION_EVENT | outbox::WRISTBAND_FACTS | outbox::DELETE_FACTS
        )
    {
        outbox::mark_delivery(conn, item.id)?;
    }
    Ok(claimed)
}

pub(super) fn flush_project_queue(
    state: &AppState,
    link: &Link,
    project: &str,
) -> Result<(), CommandError> {
    let (scopes, has_work) = {
        let conn = state.lock_db()?;
        registrations::transfer(&state.data_dir, &conn)?;
        outbox::project_queue(&conn, project)?
    };
    if !has_work {
        return Ok(());
    }
    // Check-in owns the bundle transfer slot. The sync pass can take that
    // slot later, so it must never be waited on here.
    let Ok(_worker) = WORKER.try_lock() else {
        wake_now();
        return Err(project_queue_pending());
    };
    drain(state, link, Some(&scopes))
}

pub(super) fn project_queue_pending() -> CommandError {
    CommandError::conflict(
        "projectId",
        Message::new("error.studio.projectQueuePending"),
    )
}

/// Asks the server how many sheets it reserves for each wristband and keeps
/// the answer: it is what Generate may use while offline.
fn refresh_reserved(state: &AppState, link: &Link) -> Result<(), CommandError> {
    let ids: Vec<String> = {
        let conn = state.lock_db()?;
        queue_unconfirmed_reservation_facts(&conn)?;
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
    if let Some(found) = reply.as_array() {
        apply_reserved_snapshot(&conn, found, now)?;
    }
    Ok(())
}

pub(super) fn queue_unconfirmed_reservation_facts(
    conn: &rusqlite::Connection,
) -> Result<(), CommandError> {
    let mut statement = conn.prepare(
        "SELECT w.id FROM projects_wristbands w
         JOIN system_settings s ON s.key = 'studio.reservationFacts:' || w.id
         WHERE NOT EXISTS (SELECT 1 FROM sync_projects p WHERE p.project_id = w.project_id AND p.held = 0)
           AND NOT EXISTS (SELECT 1 FROM sync_pending_takes t WHERE t.wristband_id = w.id)
           AND NOT EXISTS (SELECT 1 FROM sync_outbox o WHERE o.scope = w.id AND o.kind IN ('wristbandFacts', 'productionEvent'))",
    )?;
    let ids = statement
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        if server_link::has_reservation_coverage(conn, &id)? {
            server_link::sync_wristband(conn, &id)?;
        }
    }
    Ok(())
}

pub(super) fn apply_reserved_snapshot(
    conn: &rusqlite::Connection,
    found: &[serde_json::Value],
    now: i64,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    let held = {
        let mut statement = tx.prepare(
            "SELECT w.id FROM projects_wristbands w WHERE
              EXISTS (SELECT 1 FROM system_settings s WHERE s.key = 'studio.reservationFacts:' || w.id)
              OR EXISTS (SELECT 1 FROM sync_pending_takes t WHERE t.wristband_id = w.id)
              OR EXISTS (SELECT 1 FROM sync_outbox o WHERE o.scope = w.id AND o.kind IN ('wristbandFacts', 'productionEvent'))",
        )?;
        statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<std::collections::BTreeSet<_>>>()?
    };
    // Only unheld rows can gain allowance from the server snapshot.
    tx.execute(
        "DELETE FROM sync_reserved WHERE wristband_id NOT IN (SELECT value FROM json_each(?1))",
        [serde_json::json!(held).to_string()],
    )?;
    let mut seen = Vec::new();
    for row in found {
        let (Some(id), Some(material), Some(sheets)) = (
            row["wristbandId"].as_str(),
            row["material"].as_str(),
            row["sheets"]
                .as_u64()
                .and_then(|value| i64::try_from(value).ok()),
        ) else {
            continue;
        };
        let tracked = row["tracked"].as_bool().unwrap_or(true);
        let query = if held.contains(id) {
            "UPDATE sync_reserved SET sheets = CASE WHEN material = ?2 THEN min(sheets, ?3) ELSE 0 END,
                    tracked = max(tracked, ?4, material <> ?2), synced_at_ms = ?5 WHERE wristband_id = ?1"
        } else {
            "INSERT OR REPLACE INTO sync_reserved (wristband_id, material, sheets, tracked, synced_at_ms)
             SELECT ?1, ?2, ?3, ?4, ?5 WHERE EXISTS (SELECT 1 FROM projects_wristbands WHERE id = ?1)"
        };
        tx.execute(query, rusqlite::params![id, material, sheets, tracked, now])?;
        seen.push(id);
    }
    tx.execute("UPDATE sync_reserved SET sheets = 0, tracked = 1 WHERE wristband_id NOT IN (SELECT value FROM json_each(?1))",
        [serde_json::json!(seen).to_string()])?;
    tx.commit()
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
        registrations::transfer(&state.data_dir, &conn)?;
        let (pending, _) = outbox::counts(&conn)?;
        let failed = outbox::failed(&conn)?
            .into_iter()
            .filter(|item| item.body["returnPending"] != 1)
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
    if let Some(kind) = outbox::protected_failed_kind(&conn, id)? {
        let message = if kind == outbox::PRODUCTION_EVENT {
            "error.studio.productionReportMustRetry"
        } else {
            "error.studio.returnMustRetry"
        };
        return Err(CommandError::conflict("runKey", Message::new(message)));
    }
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
pub struct Kept {
    tables: Vec<(&'static str, Vec<String>, OwnRows)>,
    run_projects: Vec<(String, String)>,
}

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
    let mut projects = conn.prepare(
        "SELECT key, value FROM system_settings WHERE key GLOB 'studio.runProject:*'
                OR key GLOB 'studio.runMode:*' OR key GLOB 'studio.runPublication:*'
                OR key GLOB 'studio.reservationFacts:*'",
    )?;
    let run_projects = projects
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Kept {
        tables: kept,
        run_projects,
    })
}

/// Puts the sync state back in the restored database, in place of the
/// backup's own.
pub fn put_back(conn: &rusqlite::Connection, kept: Kept) -> Result<(), CommandError> {
    let tx = conn.unchecked_transaction()?;
    for (table, columns, rows) in kept.tables {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
        let list = columns.join(", ");
        let marks = vec!["?"; columns.len()].join(", ");
        let mut insert = tx.prepare(&format!("INSERT INTO {table} ({list}) VALUES ({marks})"))?;
        for row in rows {
            insert.execute(rusqlite::params_from_iter(row))?;
        }
    }
    tx.execute(
        "DELETE FROM system_settings WHERE key GLOB 'studio.runProject:*'
            OR key GLOB 'studio.runMode:*' OR key GLOB 'studio.runPublication:*'
            OR key GLOB 'studio.reservationFacts:*'",
        [],
    )?;
    for (key, project) in kept.run_projects {
        tx.execute(
            "INSERT INTO system_settings (key, value) VALUES (?1, ?2)",
            [key, project],
        )?;
    }
    tx.commit()?;
    Ok(())
}
