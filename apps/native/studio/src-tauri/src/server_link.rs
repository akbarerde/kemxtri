//! Studio's link to the ERP on `kemxtri-server`. Studio no longer touches
//! inventory, sales or the ledger: it tells the server what the wristbands
//! are (facts, from which the server keeps the material reservations) and
//! asks it to take the sheets a Generate run prints.
//!
//! Facts go through a queue, saved in the data folder, that a background
//! thread sends, so editing never waits for the network and a missed send is
//! retried, even after a restart. The sheets are taken synchronously: a run
//! that can't reach the server does not print (stage 4 adds offline
//! printing); sheets that must go back are queued until the server has them.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use kemxtri_desktop_session as session;
use kemxtri_export::{Exports, ScopeDto};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError as SharedCommandError, MessageDto, ParamDto};
use kemxtri_projects::{Projects, WristbandStatusDto};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::error::CommandError;
use crate::startup;
use crate::state::AppState;

const TIMEOUT: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_secs(15);
const FLUSH_AFTER: Duration = Duration::from_millis(800);

/// Reaching the server, signed in as the person using this PC.
struct Link {
    base_url: String,
    token: String,
    device_id: String,
}

impl Link {
    fn open(state: &AppState) -> Result<Self, CommandError> {
        let token = session::get_session(&state.keychain_id)
            .ok()
            .flatten()
            .ok_or_else(signed_out)?;
        Ok(Self {
            base_url: session::server_url(&state.data_dir, state.default_server_url)
                .trim_end_matches('/')
                .to_owned(),
            token,
            device_id: session::device_id(&state.data_dir),
        })
    }

    /// One RPC call. `key` makes a retry of a write answer as the first did.
    fn call(&self, command: &str, args: Value, key: Option<&str>) -> Result<Value, CommandError> {
        self.attempt(command, args, key)
            .map_err(|failure| match failure {
                Failure::Retry(error) | Failure::Refused(error) => error,
            })
    }

    /// [`Self::call`], telling a refusal of this request apart from a
    /// failure worth retrying.
    fn attempt(&self, command: &str, args: Value, key: Option<&str>) -> Result<Value, Failure> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        let mut request = agent
            .post(format!("{}/api/v1/rpc/{command}", self.base_url))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-device-id", &self.device_id);
        if let Some(key) = key {
            request = request.header("idempotency-key", key);
        }
        let mut response = request
            .content_type("application/json")
            .send(args.to_string())
            .map_err(|_| Failure::Retry(connect_error()))?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| Failure::Retry(connect_error()))?;
        match status {
            200..300 => Ok(body),
            // Signed out, not allowed, or too busy: may pass later.
            401 | 403 | 408 | 429 => Err(Failure::Retry(server_error(&body))),
            400..500 => Err(Failure::Refused(server_error(&body))),
            _ => Err(Failure::Retry(server_error(&body))),
        }
    }
}

enum Failure {
    /// The connection, the session or the server failed: try again later.
    Retry(CommandError),
    /// The server refused this request itself; resending won't help.
    Refused(CommandError),
}

fn connect_error() -> CommandError {
    SharedCommandError::Database {
        message: "Connect to the server to print.".into(),
        text: Message::new("error.studio.connect").into(),
    }
    .into()
}

fn signed_out() -> CommandError {
    SharedCommandError::Unauthorized {
        message: "Sign in to continue.".into(),
        text: Message::new("error.auth.signedOut").into(),
    }
    .into()
}

fn message_dto(value: &Value) -> MessageDto {
    let key = value
        .get("key")
        .and_then(Value::as_str)
        .unwrap_or("error.database")
        .to_owned();
    let params = value
        .get("params")
        .and_then(Value::as_object)
        .map(|params| {
            params
                .iter()
                .filter_map(|(name, param)| {
                    let param = if let Some(text) = param.get("text").and_then(Value::as_str) {
                        ParamDto::Text(text.to_owned())
                    } else if let Some(number) = param.get("number").and_then(Value::as_f64) {
                        ParamDto::Number(number)
                    } else {
                        ParamDto::Message(message_dto(param.get("message")?))
                    };
                    Some((name.clone(), param))
                })
                .collect()
        })
        .unwrap_or_default();
    MessageDto { key, params }
}

/// The server's `CommandError` JSON, as the same error here.
fn server_error(body: &Value) -> CommandError {
    let message = body
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("The server refused the request.")
        .to_owned();
    let text = message_dto(body.get("text").unwrap_or(&Value::Null));
    let field = body
        .get("field")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    match body.get("kind").and_then(Value::as_str) {
        Some("Validation") => SharedCommandError::Validation {
            field,
            message,
            text,
        },
        Some("NotFound") => SharedCommandError::NotFound { message, text },
        Some("Conflict") => SharedCommandError::Conflict {
            field,
            message,
            text,
        },
        Some("Unauthorized") => SharedCommandError::Unauthorized { message, text },
        Some("Forbidden") => SharedCommandError::Forbidden { message, text },
        Some("Render") => SharedCommandError::Render { message, text },
        _ => SharedCommandError::Database { message, text },
    }
    .into()
}

// ---- the sheets of a Generate run -------------------------------------

/// Takes `sheets` of `material` on the server for one Generate run; `run_key`
/// makes a retry take them once. `Ok(false)`: the material isn't stocked in
/// sheets, so nothing was taken. Short stock refuses with the server's
/// `error.inventory.shortStock`.
pub fn take_sheets(
    state: &AppState,
    wristband_id: &str,
    material: &str,
    sheets: u32,
    reference: &str,
    run_key: &str,
) -> Result<bool, CommandError> {
    let reply = Link::open(state)?.call(
        "production_take",
        json!({
            "wristbandId": wristband_id,
            "material": material,
            "sheets": sheets,
            "reference": reference,
            "runKey": run_key,
        }),
        Some(&format!("take:{run_key}")),
    )?;
    Ok(reply.get("taken").and_then(Value::as_bool).unwrap_or(false))
}

/// Gives a run's sheets back (its files never appeared).
fn return_sheets(state: &AppState, run_key: &str) -> Result<(), CommandError> {
    Link::open(state)?.call(
        "production_return",
        json!({ "runKey": run_key }),
        Some(&format!("return:{run_key}")),
    )?;
    Ok(())
}

// ---- the queue: facts, deletes and sheets to give back -----------------

/// What the server still has to hear. Kept in `server-queue.json` in the
/// data folder, so a change made offline (or just before closing) is sent
/// at the next start instead of being lost.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Pending {
    /// Wristbands whose facts changed.
    sync: BTreeSet<String>,
    /// Projects whose facts changed (created, renamed).
    projects: BTreeSet<String>,
    delete_wristbands: BTreeSet<String>,
    delete_projects: BTreeSet<String>,
    /// Generate runs whose sheets go back to stock.
    returns: BTreeSet<String>,
    /// Generate runs between taking their sheets and publishing their files.
    /// One still here at start never finished, so its sheets go back.
    open_runs: BTreeSet<String>,
    /// Send every project and wristband.
    everything: bool,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.sync.is_empty()
            && self.projects.is_empty()
            && self.delete_wristbands.is_empty()
            && self.delete_projects.is_empty()
            && self.returns.is_empty()
            && !self.everything
    }

    /// Puts back work that could not be sent.
    fn merge(&mut self, work: Pending) {
        self.sync.extend(work.sync);
        self.projects.extend(work.projects);
        self.delete_wristbands.extend(work.delete_wristbands);
        self.delete_projects.extend(work.delete_projects);
        self.returns.extend(work.returns);
        self.open_runs.extend(work.open_runs);
        self.everything |= work.everything;
    }
}

static PENDING: Mutex<Pending> = Mutex::new(Pending {
    sync: BTreeSet::new(),
    projects: BTreeSet::new(),
    delete_wristbands: BTreeSet::new(),
    delete_projects: BTreeSet::new(),
    returns: BTreeSet::new(),
    open_runs: BTreeSet::new(),
    everything: false,
});
static WAKE: Condvar = Condvar::new();
static QUEUE_FILE: OnceLock<PathBuf> = OnceLock::new();
const QUEUE_FILE_NAME: &str = "server-queue.json";

fn pending() -> MutexGuard<'static, Pending> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Writes the queue to disk (replacing the file in one step). Failures are
/// logged: the queue in memory still works until the app closes.
fn save(pending: &Pending) {
    let Some(path) = QUEUE_FILE.get() else {
        return;
    };
    let saved = serde_json::to_vec(pending)
        .map_err(std::io::Error::other)
        .and_then(|bytes| {
            let part = path.with_extension("json.part");
            std::fs::write(&part, bytes)?;
            std::fs::rename(&part, path)
        });
    if let Err(error) = saved {
        startup::log(&format!("Couldn't save the server queue: {error}"));
    }
}

fn queue(change: impl FnOnce(&mut Pending)) {
    let mut pending = pending();
    change(&mut pending);
    save(&pending);
    WAKE.notify_one();
}

/// The wristband changed (material, quantity, what it printed): tell the server.
pub fn sync_wristband(wristband_id: &str) {
    queue(|p| {
        p.delete_wristbands.remove(wristband_id);
        p.sync.insert(wristband_id.to_owned());
    });
}

/// The project was created or renamed: tell the server.
pub fn sync_project(project_id: &str) {
    queue(|p| {
        p.projects.insert(project_id.to_owned());
    });
}

/// The wristband was deleted: the server frees its reservation.
pub fn delete_wristband(wristband_id: &str) {
    queue(|p| {
        p.sync.remove(wristband_id);
        p.delete_wristbands.insert(wristband_id.to_owned());
    });
}

/// The project (and its wristbands) was deleted.
pub fn delete_project(project_id: &str) {
    queue(|p| {
        p.projects.remove(project_id);
        p.delete_projects.insert(project_id.to_owned());
    });
}

/// Sends every project and wristband (at start).
pub fn sync_everything() {
    queue(|p| p.everything = true);
}

/// The project and wristband ids on this PC, to compare across a restore.
pub struct LocalIds {
    projects: BTreeSet<String>,
    wristbands: BTreeSet<String>,
}

pub fn local_ids(conn: &Connection) -> Result<LocalIds, CommandError> {
    let projects = Projects::new(conn, &SystemClock);
    Ok(LocalIds {
        projects: projects
            .list_projects()?
            .into_iter()
            .map(|project| project.id)
            .collect(),
        wristbands: projects
            .list_wristbands(None)?
            .into_iter()
            .map(|wristband| wristband.id)
            .collect(),
    })
}

/// The data was replaced (a restore): what is gone is deleted on the server,
/// and everything else is sent again.
pub fn replaced(before: LocalIds, after: &LocalIds) {
    queue(|p| {
        for id in before.wristbands.difference(&after.wristbands) {
            p.sync.remove(id);
            p.delete_wristbands.insert(id.clone());
        }
        for id in before.projects.difference(&after.projects) {
            p.projects.remove(id);
            p.delete_projects.insert(id.clone());
        }
        p.everything = true;
    });
}

/// A Generate run is about to take sheets: until [`finish_run`], it counts
/// as unfinished, so a crash gives its sheets back at the next start.
pub fn begin_run(run_key: &str) {
    queue(|p| {
        p.open_runs.insert(run_key.to_owned());
    });
}

/// The run's files are published: its sheets stay taken.
pub fn finish_run(run_key: &str) {
    queue(|p| {
        p.open_runs.remove(run_key);
    });
}

/// The run printed nothing: its sheets go back now, or as soon as the
/// server can be reached. Never call it while holding the database lock.
pub fn return_run(state: &AppState, run_key: &str) {
    if let Err(error) = return_sheets(state, run_key) {
        startup::log(&format!(
            "Couldn't return the sheets of run {run_key} yet; queued: {error}"
        ));
        queue(|p| {
            p.open_runs.remove(run_key);
            p.returns.insert(run_key.to_owned());
        });
    } else {
        finish_run(run_key);
    }
}

/// A wristband's facts as the server wants them, read from this PC's data.
fn wristband_facts(conn: &Connection, id: &str) -> Result<Value, CommandError> {
    let wristband = Projects::new(conn, &SystemClock).get_wristband(id)?;
    let exports = Exports::new(conn, &SystemClock);
    let locked = kemxtri_dataset::Datasets::new(conn, &SystemClock).is_export_locked(id)?;
    let printed_last_row = if locked {
        exports.last_printed(id)?.map(|run| run.last_row)
    } else {
        None
    };
    // Codes in use: active ones in the registry.
    let issued_codes: i64 = conn.query_row(
        "SELECT COUNT(*) FROM dataset_issued_codes WHERE wristband_id = ?1 AND status = 'active'",
        [id],
        |row| row.get(0),
    )?;
    let status = match wristband.status {
        WristbandStatusDto::InProgress => "in_progress",
        WristbandStatusDto::ReadyToExport => "ready_to_export",
        WristbandStatusDto::Exported => "exported",
    };
    // Every run, so none is missed when several happen between two sends.
    let export_runs: Vec<Value> = exports
        .all_runs()?
        .into_iter()
        .filter(|run| run.wristband_id == id)
        .map(|run| {
            json!({
                "id": run.id,
                "scope": match run.scope {
                    ScopeDto::All => "all",
                    ScopeDto::NewRows => "new_rows",
                    ScopeDto::Reprint => "reprint",
                },
                "firstRow": run.first_row,
                "lastRow": run.last_row,
                "firstSheet": run.first_sheet,
                "lastSheet": run.last_sheet,
                "generatedAtMs": run.generated_at_ms as i64,
            })
        })
        .collect();
    Ok(json!({
        "id": wristband.id,
        "projectId": wristband.project_id,
        "name": wristband.name,
        "material": wristband.material,
        "quantity": wristband.quantity,
        "printedLastRow": printed_last_row,
        "exportLocked": locked,
        "status": status,
        "issuedCodes": issued_codes,
        "exportRuns": export_runs,
    }))
}

fn project_facts(conn: &Connection, id: &str) -> Result<Value, CommandError> {
    let project = Projects::new(conn, &SystemClock).get_project(id)?;
    Ok(json!({
        "id": project.id,
        "name": project.name,
        "customerId": null,
        "salesOrderId": null,
        "status": "active",
    }))
}

/// Sends everything queued. A failure leaves it queued for the next try.
fn flush(app: &AppHandle) -> Result<(), CommandError> {
    let state = app.state::<AppState>();
    let work = {
        let mut pending = pending();
        let open_runs = std::mem::take(&mut pending.open_runs);
        let work = std::mem::take(&mut *pending);
        pending.open_runs = open_runs;
        work
    };
    if work.is_empty() {
        return Ok(());
    }
    let sent = send(&state, &work);
    let mut pending = pending();
    if sent.is_err() {
        pending.merge(work);
    }
    save(&pending);
    sent
}

/// One call whose refusal concerns only this item: it is logged and
/// skipped, so one bad fact can't hold up the rest. A connection problem
/// (or being signed out) stops the send, and everything is tried again.
fn deliver(link: &Link, command: &str, args: Value, key: Option<&str>) -> Result<(), CommandError> {
    match link.attempt(command, args, key) {
        Ok(_) => Ok(()),
        Err(Failure::Refused(error)) => {
            startup::log(&format!("The server refused {command}; skipped: {error}"));
            Ok(())
        }
        Err(Failure::Retry(error)) => Err(error),
    }
}

fn send(state: &AppState, work: &Pending) -> Result<(), CommandError> {
    let link = Link::open(state)?;
    let mut wristbands = work.sync.clone();
    let mut projects = work.projects.clone();
    if work.everything {
        let ids = local_ids(&*state.lock_db()?)?;
        wristbands.extend(ids.wristbands);
        projects.extend(ids.projects);
    }
    for id in &work.delete_wristbands {
        deliver(
            &link,
            "studio_delete_facts",
            json!({ "wristbandId": id }),
            None,
        )?;
    }
    for id in &work.delete_projects {
        deliver(
            &link,
            "studio_delete_facts",
            json!({ "projectId": id }),
            None,
        )?;
    }
    // Read under the lock, send outside it. Anything deleted since it was
    // queued has nothing to tell (its delete is queued too).
    let wristband_facts: Vec<Value> = {
        let conn = state.lock_db()?;
        wristbands
            .iter()
            .filter_map(|id| wristband_facts(&conn, id).ok())
            .collect()
    };
    // A wristband's project must be known on the server before it is.
    projects.extend(
        wristband_facts
            .iter()
            .filter_map(|facts| facts["projectId"].as_str().map(str::to_owned)),
    );
    let project_facts: Vec<Value> = {
        let conn = state.lock_db()?;
        projects
            .iter()
            .filter_map(|id| project_facts(&conn, id).ok())
            .collect()
    };
    for facts in project_facts {
        deliver(&link, "studio_project_facts", facts, None)?;
    }
    for facts in wristband_facts {
        deliver(&link, "studio_wristband_facts", facts, None)?;
    }
    for run_key in &work.returns {
        deliver(
            &link,
            "production_return",
            json!({ "runKey": run_key }),
            Some(&format!("return:{run_key}")),
        )?;
    }
    Ok(())
}

/// Loads the saved queue and starts the thread that sends it.
pub fn start(app: AppHandle) {
    let path = app.state::<AppState>().data_dir.join(QUEUE_FILE_NAME);
    let saved: Option<Pending> = std::fs::read(&path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let _ = QUEUE_FILE.set(path);
    queue(|p| {
        if let Some(saved) = saved {
            p.merge(saved);
        }
        // Runs still open were cut off by the app closing: nothing was
        // published, so their sheets go back.
        let open = std::mem::take(&mut p.open_runs);
        p.returns.extend(open);
        p.everything = true;
    });
    std::thread::spawn(move || {
        loop {
            {
                let mut pending = pending();
                while pending.is_empty() {
                    pending = WAKE.wait(pending).unwrap_or_else(|e| e.into_inner());
                }
            }
            std::thread::sleep(FLUSH_AFTER);
            if let Err(error) = flush(&app) {
                // Offline or signed out: try again in a while.
                startup::log(&format!(
                    "Couldn't send wristband facts to the server: {error}"
                ));
                std::thread::sleep(RETRY);
            }
        }
    });
}
