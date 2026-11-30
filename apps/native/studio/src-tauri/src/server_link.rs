//! Studio's link to the ERP on `kemxtri-server`. Studio no longer touches
//! inventory, sales or the ledger: it tells the server what the wristbands
//! are (facts, from which the server keeps the material reservations) and
//! asks it to take the sheets a Generate run prints.
//!
//! Facts go through a small in-memory queue that a background thread sends,
//! so editing never waits for the network and a missed send is retried. The
//! sheets are taken synchronously: a run that can't reach the server does not
//! print (stage 4 adds offline printing).

use std::collections::BTreeSet;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use kemxtri_desktop_session as session;
use kemxtri_export::{Exports, ScopeDto};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError as SharedCommandError, MessageDto, ParamDto};
use kemxtri_projects::{Projects, WristbandStatusDto};
use rusqlite::Connection;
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
            .map_err(|_| connect_error())?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| connect_error())?;
        if (200..300).contains(&status) {
            Ok(body)
        } else {
            Err(server_error(&body))
        }
    }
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
/// `error.inventory.insufficientStock`.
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
pub fn return_sheets(state: &AppState, run_key: &str) -> Result<(), CommandError> {
    Link::open(state)?.call(
        "production_return",
        json!({ "runKey": run_key }),
        Some(&format!("return:{run_key}")),
    )?;
    Ok(())
}

// ---- wristband and project facts ---------------------------------------

#[derive(Default)]
struct Pending {
    sync: BTreeSet<String>,
    delete_wristbands: BTreeSet<String>,
    delete_projects: BTreeSet<String>,
    everything: bool,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.sync.is_empty()
            && self.delete_wristbands.is_empty()
            && self.delete_projects.is_empty()
            && !self.everything
    }
}

static PENDING: Mutex<Pending> = Mutex::new(Pending {
    sync: BTreeSet::new(),
    delete_wristbands: BTreeSet::new(),
    delete_projects: BTreeSet::new(),
    everything: false,
});
static WAKE: Condvar = Condvar::new();

fn queue(change: impl FnOnce(&mut Pending)) {
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    change(&mut pending);
    WAKE.notify_one();
}

/// The wristband changed (material, quantity, what it printed): tell the server.
pub fn sync_wristband(wristband_id: &str) {
    queue(|p| {
        p.delete_wristbands.remove(wristband_id);
        p.sync.insert(wristband_id.to_owned());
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
        p.delete_projects.insert(project_id.to_owned());
    });
}

/// Sends every project and wristband (at start, and after a restore).
pub fn sync_everything() {
    queue(|p| p.everything = true);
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
    let export_run = exports.latest(id)?.map(|run| {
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
    });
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
        "exportRun": export_run,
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
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *pending)
    };
    if work.is_empty() {
        return Ok(());
    }
    let sent = send(&state, &work);
    if sent.is_err() {
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        pending.sync.extend(work.sync);
        pending.delete_wristbands.extend(work.delete_wristbands);
        pending.delete_projects.extend(work.delete_projects);
        pending.everything |= work.everything;
    }
    sent
}

fn send(state: &AppState, work: &Pending) -> Result<(), CommandError> {
    let link = Link::open(state)?;
    let mut sync = work.sync.clone();
    if work.everything {
        let conn = state.lock_db()?;
        sync.extend(
            Projects::new(&conn, &SystemClock)
                .list_wristbands(None)?
                .into_iter()
                .map(|wristband| wristband.id),
        );
    }
    for id in &work.delete_wristbands {
        link.call("studio_delete_facts", json!({ "wristbandId": id }), None)?;
    }
    for id in &work.delete_projects {
        link.call("studio_delete_facts", json!({ "projectId": id }), None)?;
    }
    for id in &sync {
        // Read under the lock, send outside it.
        let facts = {
            let conn = state.lock_db()?;
            match wristband_facts(&conn, id) {
                Ok(wristband) => {
                    let project_id = wristband["projectId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned();
                    Some((project_facts(&conn, &project_id)?, wristband))
                }
                // Deleted since it was queued: nothing to tell.
                Err(_) => None,
            }
        };
        if let Some((project, wristband)) = facts {
            link.call("studio_project_facts", project, None)?;
            link.call("studio_wristband_facts", wristband, None)?;
        }
    }
    Ok(())
}

/// Starts the thread that sends queued facts.
pub fn start(app: AppHandle) {
    sync_everything();
    std::thread::spawn(move || {
        loop {
            {
                let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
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
