//! Studio's link to the ERP on `kemxtri-server`. Studio no longer touches
//! inventory, sales or the ledger: it tells the server what the wristbands
//! are (facts, from which the server keeps the material reservations) and
//! asks it to take the sheets a Generate run prints.
//!
//! Facts and deletes go through the outbox (`sync`), written in the same
//! transaction as the change they report and sent by a background thread, so
//! editing never waits for the network and a missed send is retried, even
//! after a restart. The sheets of an online Generate run are taken
//! synchronously; a run that can't reach the server prints offline within the
//! sheets already reserved for its wristband (see `workflows::generate`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use kemxtri_desktop_session as session;
use kemxtri_export::{Exports, ScopeDto};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError as SharedCommandError, MessageDto, ParamDto};
use kemxtri_projects::{Projects, WristbandStatusDto};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::error::CommandError;
use crate::startup;
use crate::state::AppState;
use crate::sync;
use crate::sync::outbox::{
    self, CODES_RETIRE, DELETE_FACTS, PRODUCTION_EVENT, PRODUCTION_RETURN, PROJECT_FACTS,
    WRISTBAND_FACTS,
};

/// The API version this app speaks (`@workspace/session` has the same).
const API_VERSION: u64 = 1;
/// Whether the server's API version was found right since the connection
/// last failed. A server updated beyond this build is never written to.
static VERSION_OK: AtomicBool = AtomicBool::new(false);

const TIMEOUT: Duration = Duration::from_secs(30);
const PING_TIMEOUT: Duration = Duration::from_secs(4);
/// A bundle can be big and the line slow.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(900);

/// Reaching the server, signed in as the person using this PC.
pub(crate) struct Link {
    base_url: String,
    token: String,
    device_id: String,
}

impl Link {
    pub(crate) fn open(state: &AppState) -> Result<Self, CommandError> {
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

    pub(crate) fn device_id(&self) -> &str {
        &self.device_id
    }

    /// Asks the server for its API version (once after each lost
    /// connection) and refuses to go on when it is not the one this build
    /// speaks: nothing is sent to a server that needs a newer Studio. The
    /// refusal can be retried, so queued work waits for the update.
    fn ensure_current(&self) -> Result<(), Failure> {
        if VERSION_OK.load(Ordering::Relaxed) {
            return Ok(());
        }
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        let mut response = agent
            .post(format!("{}/api/v1/rpc/app_info", self.base_url))
            .content_type("application/json")
            .send("{}")
            .map_err(|_| offline())?;
        let body: Value = response.body_mut().read_json().map_err(|_| offline())?;
        if body["apiVersion"].as_u64() == Some(API_VERSION) {
            VERSION_OK.store(true, Ordering::Relaxed);
            Ok(())
        } else {
            Err(Failure::Retry(update_required()))
        }
    }

    /// Whether the server answers at all (it needs no sign-in to).
    pub(crate) fn reachable(&self) -> bool {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(PING_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        agent
            .get(format!("{}/api/health", self.base_url))
            .call()
            .is_ok_and(|response| response.status().is_success())
    }

    /// One RPC call. `key` makes a retry of a write answer as the first did.
    pub(crate) fn call(
        &self,
        command: &str,
        args: Value,
        key: Option<&str>,
    ) -> Result<Value, CommandError> {
        self.attempt(command, args, key)
            .map_err(|failure| match failure {
                Failure::Retry(error) | Failure::Refused(error) | Failure::Locked(error) => error,
            })
    }

    /// [`Self::call`], telling a refusal of this request apart from a
    /// failure worth retrying.
    pub(crate) fn attempt(
        &self,
        command: &str,
        args: Value,
        key: Option<&str>,
    ) -> Result<Value, Failure> {
        self.ensure_current()?;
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
            .map_err(|_| offline())?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| offline())?;
        classify(status, &body)
    }
}

impl Link {
    /// Uploads a project's bundle (the file's bytes are the body). `query`
    /// carries what the server checks: the base version, the hash, the name.
    /// `deadline`: the upload gives up then (closing Studio waits only so long).
    pub(crate) fn upload_bundle(
        &self,
        project_id: &str,
        query: &[(&str, String)],
        file: &std::fs::File,
        deadline: Option<std::time::Instant>,
    ) -> Result<Value, Failure> {
        self.ensure_current()?;
        let timeout = deadline.map_or(TRANSFER_TIMEOUT, |deadline| {
            deadline
                .saturating_duration_since(std::time::Instant::now())
                .clamp(Duration::from_secs(1), TRANSFER_TIMEOUT)
        });
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into();
        let mut request = agent
            .put(format!(
                "{}/api/v1/studio/bundles/{project_id}",
                self.base_url
            ))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-device-id", &self.device_id)
            .content_type("application/octet-stream");
        for (name, value) in query {
            request = request.query(*name, value.as_str());
        }
        let mut response = request
            .send(file)
            .map_err(|_| offline())?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| offline())?;
        classify(status, &body)
    }

    /// Downloads a bundle into `to`; returns its version and SHA-256 (hex),
    /// checked against what the server announced.
    pub(crate) fn download_bundle(
        &self,
        project_id: &str,
        version: Option<u32>,
        to: &std::path::Path,
    ) -> Result<(u32, String), Failure> {
        use sha2::{Digest, Sha256};
        use std::io::{Read, Write};

        self.ensure_current()?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TRANSFER_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        let which = version.map_or_else(|| "latest".to_owned(), |version| version.to_string());
        let mut response = agent
            .get(format!(
                "{}/api/v1/studio/bundles/{project_id}/{which}",
                self.base_url
            ))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-device-id", &self.device_id)
            .call()
            .map_err(|_| offline())?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);
            return classify(status, &body).map(|_| (0, String::new()));
        }
        let announced = response
            .headers()
            .get("x-bundle-sha256")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let got_version = response
            .headers()
            .get("x-bundle-version")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let broken = |_| offline();
        let mut file = std::fs::File::create(to).map_err(broken)?;
        let mut hash = Sha256::new();
        let mut reader = response.body_mut().as_reader();
        let mut buffer = vec![0_u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buffer).map_err(broken)?;
            if n == 0 {
                break;
            }
            hash.update(&buffer[..n]);
            file.write_all(&buffer[..n]).map_err(broken)?;
        }
        file.sync_all().map_err(broken)?;
        let sha: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if sha != announced {
            let _ = std::fs::remove_file(to);
            return Err(offline());
        }
        Ok((got_version, sha))
    }
}

/// How a reply is told apart: done, worth retrying, or a refusal.
pub(crate) fn classify(status: u16, body: &Value) -> Result<Value, Failure> {
    match status {
        200..300 => Ok(body.clone()),
        // Signed out, not allowed, or too busy: may pass later.
        401 | 403 | 408 | 429 => Err(Failure::Retry(server_error(body))),
        // Another PC holds the project: it may be released.
        409 if body["text"]["key"].as_str() == Some("error.studio.locked") => {
            Err(Failure::Locked(server_error(body)))
        }
        400..500 => Err(Failure::Refused(server_error(body))),
        _ => Err(Failure::Retry(server_error(body))),
    }
}

pub(crate) enum Failure {
    /// The connection, the session or the server failed: try again later.
    Retry(CommandError),
    /// The server refused this request itself; resending won't help.
    Refused(CommandError),
    /// Another PC holds the project: wait until it lets go.
    Locked(CommandError),
}

/// The key of the message an error carries (what the footer translates).
pub(crate) fn error_key(error: &CommandError) -> String {
    serde_json::to_value(error)
        .ok()
        .and_then(|value| value["text"]["key"].as_str().map(str::to_owned))
        .unwrap_or_else(|| error.to_string())
}

/// A connection failure: the server's version is looked at again next time.
fn offline() -> Failure {
    VERSION_OK.store(false, Ordering::Relaxed);
    Failure::Retry(connect_error())
}

/// The server speaks a newer API than this build: Studio must be updated.
pub(crate) fn update_required() -> CommandError {
    SharedCommandError::Database {
        message: "Update KEMXTRI Studio to keep working with the server.".into(),
        text: Message::new("error.studio.updateRequired").into(),
    }
    .into()
}

pub(crate) fn connect_error() -> CommandError {
    SharedCommandError::Database {
        message: "Connect to the server to print.".into(),
        text: Message::new("error.studio.connect").into(),
    }
    .into()
}

pub(crate) fn signed_out() -> CommandError {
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
pub(crate) fn server_error(body: &Value) -> CommandError {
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
    let taken = reply.get("taken").and_then(Value::as_bool).unwrap_or(false);
    if taken {
        spend_reserved(&*state.lock_db()?, wristband_id, i64::from(sheets))?;
    }
    Ok(taken)
}

/// Sheets the server has just taken for the wristband no longer count as
/// reserved here, until the next look at the server says how many are.
/// Otherwise a run printed offline right after could use them again.
pub(crate) fn spend_reserved(
    conn: &Connection,
    wristband_id: &str,
    sheets: i64,
) -> Result<(), CommandError> {
    conn.execute(
        "UPDATE sync_reserved SET sheets = MAX(sheets - ?2, 0) WHERE wristband_id = ?1",
        params![wristband_id, sheets],
    )
    .map_err(storage)?;
    Ok(())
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

// ---- the code registry --------------------------------------------------

/// Codes in one call to the server.
pub(crate) const CODES_PER_CALL: usize = 1_000;

/// Registers `codes` of a wristband on the server; returns the ones another
/// wristband already has. `Unavailable`-style failures come back as the
/// connection error.
pub(crate) fn register_codes(
    link: &Link,
    wristband_id: &str,
    project_id: &str,
    source: &str,
    codes: &[String],
) -> Result<Vec<String>, CommandError> {
    let reply = link.call(
        "codes_register",
        json!({
            "wristbandId": wristband_id,
            "projectId": project_id,
            "source": source,
            "codes": codes,
        }),
        None,
    )?;
    Ok(reply["taken"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|code| code.as_str().map(str::to_owned))
        .collect())
}

/// The wristband's codes are retired in the registry: queued in the same
/// transaction as the change, sent with the rest. `None`: all of them.
pub fn retire_codes(
    conn: &Connection,
    wristband_id: &str,
    codes: Option<&[String]>,
) -> Result<(), CommandError> {
    match codes {
        None => outbox::enqueue(
            conn,
            CODES_RETIRE,
            wristband_id,
            &json!({ "wristbandId": wristband_id, "codes": null }),
        )
        .map_err(storage)?,
        Some(codes) => {
            for chunk in codes.chunks(CODES_PER_CALL) {
                outbox::enqueue(
                    conn,
                    CODES_RETIRE,
                    wristband_id,
                    &json!({ "wristbandId": wristband_id, "codes": chunk }),
                )
                .map_err(storage)?;
            }
        }
    }
    sync::wake();
    Ok(())
}

/// The registry as the dataset module sees it: new codes are registered on
/// the server (so every PC draws unique ones), retirements go through the
/// outbox.
///
/// Registering happens inside the change's transaction. Should that change
/// not be committed (see [`Self::committed`]), the codes it registered are
/// retired again when the registry is dropped, so they don't stay taken on
/// the server for nothing. Declare the registry before the transaction, so
/// the transaction is rolled back first.
pub struct ServerRegistry<'a> {
    state: &'a AppState,
    conn: &'a Connection,
    registered: std::cell::RefCell<Vec<(String, Vec<String>)>>,
    committed: std::cell::Cell<bool>,
}

impl<'a> ServerRegistry<'a> {
    pub fn new(state: &'a AppState, conn: &'a Connection) -> Self {
        Self {
            state,
            conn,
            registered: Default::default(),
            committed: Default::default(),
        }
    }

    /// The change went through: the codes it registered are in use.
    pub fn committed(&self) {
        self.committed.set(true);
    }

    fn note(&self, wristband_id: &str, codes: &[String]) {
        if !codes.is_empty() {
            self.registered
                .borrow_mut()
                .push((wristband_id.to_owned(), codes.to_vec()));
        }
    }
}

impl Drop for ServerRegistry<'_> {
    fn drop(&mut self) {
        if self.committed.get() {
            return;
        }
        for (wristband_id, codes) in self.registered.take() {
            if let Err(error) = retire_codes(self.conn, &wristband_id, Some(&codes)) {
                startup::log(&format!(
                    "Couldn't queue the retirement of unused codes of {wristband_id}: {error}"
                ));
            }
        }
    }
}

impl kemxtri_dataset::CodeRegistry for ServerRegistry<'_> {
    fn reserve_range(
        &self,
        wristband_id: &str,
        project_id: &str,
        codes: &[String],
    ) -> Result<(), kemxtri_dataset::RegistryError> {
        use kemxtri_dataset::RegistryError;
        let link = Link::open(self.state).map_err(|_| RegistryError::Unavailable)?;
        match link.attempt(
            "codes_reserve_range",
            json!({
                "wristbandId": wristband_id, "projectId": project_id, "codes": codes,
            }),
            None,
        ) {
            Ok(_) => {
                self.note(wristband_id, codes);
                Ok(())
            }
            Err(Failure::Refused(error))
                if error_key(&error) == "error.dataset.numberRangeTaken" =>
            {
                Err(RegistryError::RangeTaken)
            }
            Err(Failure::Refused(error)) => Err(RegistryError::Failed(error.to_string())),
            Err(Failure::Retry(_) | Failure::Locked(_)) => Err(RegistryError::Unavailable),
        }
    }

    fn register(
        &self,
        wristband_id: &str,
        project_id: &str,
        source: &str,
        codes: &[String],
    ) -> Result<Vec<String>, kemxtri_dataset::RegistryError> {
        use kemxtri_dataset::RegistryError;
        let link = Link::open(self.state).map_err(|_| RegistryError::Unavailable)?;
        let mut taken = Vec::new();
        for chunk in codes.chunks(CODES_PER_CALL) {
            let reply = link
                .attempt(
                    "codes_register",
                    json!({
                        "wristbandId": wristband_id,
                        "projectId": project_id,
                        "source": source,
                        "codes": chunk,
                    }),
                    None,
                )
                .map_err(|failure| match failure {
                    Failure::Refused(error) => RegistryError::Failed(error.to_string()),
                    Failure::Retry(_) | Failure::Locked(_) => RegistryError::Unavailable,
                })?;
            let refused: BTreeSet<&str> = reply["taken"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let kept: Vec<String> = chunk
                .iter()
                .filter(|code| !refused.contains(code.as_str()))
                .cloned()
                .collect();
            self.note(wristband_id, &kept);
            taken.extend(refused.into_iter().map(str::to_owned));
        }
        if !taken.is_empty() {
            startup::log(&format!(
                "{} of {} drawn codes were already registered; drawing others",
                taken.len(),
                codes.len()
            ));
        }
        Ok(taken)
    }

    fn retire(
        &self,
        wristband_id: &str,
        codes: Option<&[String]>,
    ) -> Result<(), kemxtri_dataset::RegistryError> {
        retire_codes(self.conn, wristband_id, codes)
            .map_err(|error| kemxtri_dataset::RegistryError::Failed(error.to_string()))
    }
}

// ---- offline printing ---------------------------------------------------

/// Whether the server answers right now: the way a Generate run goes
/// (online: it takes the sheets first; offline: within the reservation).
pub fn reachable_now(state: &AppState) -> bool {
    Link::open(state).is_ok_and(|link| link.reachable())
}

fn offline_short() -> CommandError {
    CommandError::validation("sheets", Message::new("error.generate.offlineShort"))
}

/// Refuses an offline run that needs more sheets than the wristband has
/// reserved as of the last sync (less the offline runs not yet reported):
/// those are the only sheets nobody else can take.
pub fn ensure_offline_allowed(
    state: &AppState,
    wristband_id: &str,
    sheets: u32,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let reserved: Option<(i64, i64)> = conn
        .query_row(
            "SELECT sheets, tracked FROM sync_reserved WHERE wristband_id = ?1",
            [wristband_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(storage)?;
    // Never synced: nothing says how many sheets are held for it.
    let Some((reserved, tracked)) = reserved else {
        return Err(offline_short());
    };
    // Material not followed in sheets: nothing limits printing.
    if tracked == 0 {
        return Ok(());
    }
    let unsent = unreported_sheets(&conn, wristband_id)?;
    if i64::from(sheets) > reserved - unsent {
        return Err(offline_short());
    }
    Ok(())
}

/// The sheets of the wristband's offline runs the server has not heard of yet.
fn unreported_sheets(conn: &Connection, wristband_id: &str) -> Result<i64, CommandError> {
    let mut statement = conn
        .prepare("SELECT body FROM sync_outbox WHERE kind = ?1 AND scope = ?2")
        .map_err(storage)?;
    let bodies: Vec<String> = statement
        .query_map(params![PRODUCTION_EVENT, wristband_id], |row| row.get(0))
        .map_err(storage)?
        .collect::<Result<_, _>>()
        .map_err(storage)?;
    Ok(bodies
        .iter()
        .filter_map(|body| serde_json::from_str::<Value>(body).ok())
        .filter_map(|body| body["sheets"].as_i64())
        .sum())
}

/// An offline run's files are written: it is recorded with its report to the
/// server, and counts as unfinished until the files are published.
pub fn record_offline_run(
    conn: &Connection,
    wristband_id: &str,
    run_key: &str,
    event: &Value,
) -> Result<(), CommandError> {
    outbox::enqueue(conn, PRODUCTION_EVENT, wristband_id, event).map_err(storage)?;
    conn.execute(
        "INSERT OR REPLACE INTO sync_pending_takes (run_key, wristband_id, started_at_ms)
         VALUES (?1, ?2, ?3)",
        params![run_key, wristband_id, SystemClock.now_unix_ms()],
    )
    .map_err(storage)?;
    sync::wake();
    Ok(())
}

/// An offline run's files never appeared: the report is dropped before it
/// is sent, or, when it already went, the sheets are given back. Nothing to
/// undo for a run that was never recorded.
pub fn undo_offline_run(state: &AppState, run_key: &str) {
    let undone = state.lock_db().and_then(|conn| {
        let tx = conn.unchecked_transaction().map_err(storage)?;
        let recorded: bool = tx
            .query_row(
                "SELECT 1 FROM sync_pending_takes WHERE run_key = ?1",
                [run_key],
                |_| Ok(true),
            )
            .optional()
            .map_err(storage)?
            .is_some();
        if recorded {
            drop_event_or_return(&tx, run_key)?;
            tx.execute(
                "DELETE FROM sync_pending_takes WHERE run_key = ?1",
                [run_key],
            )
            .map_err(storage)?;
        }
        tx.commit().map_err(storage)?;
        Ok(())
    });
    match undone {
        Ok(()) => sync::wake(),
        Err(error) => startup::log(&format!("Couldn't undo offline run {run_key}: {error}")),
    }
}

/// The report of the run has not been sent: it is dropped. Otherwise the
/// server consumed the sheets already (or may have: the report is on its
/// way right now), and they go back. A return of a run the server never
/// heard of only records that the run is over.
fn drop_event_or_return(conn: &Connection, run_key: &str) -> Result<(), CommandError> {
    let ids: Vec<i64> = {
        let mut statement = conn
            .prepare(
                "SELECT id FROM sync_outbox WHERE kind = ?1
                 AND json_extract(body, '$.runKey') = ?2",
            )
            .map_err(storage)?;
        statement
            .query_map(params![PRODUCTION_EVENT, run_key], |row| row.get(0))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)?
    };
    for id in &ids {
        outbox::sent(conn, *id).map_err(storage)?;
    }
    let in_flight = outbox::in_flight();
    if ids.is_empty() || ids.iter().any(|id| Some(*id) == in_flight) {
        outbox::enqueue(
            conn,
            PRODUCTION_RETURN,
            &format!("run:{run_key}"),
            &json!({ "runKey": run_key }),
        )
        .map_err(storage)?;
    }
    Ok(())
}

// ---- facts, deletes and sheets to give back, through the outbox --------

fn storage(error: rusqlite::Error) -> CommandError {
    CommandError::from(error)
}

/// The wristband changed (material, quantity, what it printed): the server
/// is told in the same transaction as the change.
pub fn sync_wristband(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let facts = wristband_facts(conn, wristband_id)?;
    // The wristband's project must be known on the server before it is.
    if let Some(project) = facts["projectId"].as_str() {
        let project = project.to_owned();
        outbox::enqueue_unless_same(
            conn,
            PROJECT_FACTS,
            &project,
            &project_facts(conn, &project)?,
        )
        .map_err(storage)?;
    }
    outbox::enqueue_unless_same(conn, WRISTBAND_FACTS, wristband_id, &facts).map_err(storage)?;
    sync::wake();
    Ok(())
}

/// The project was created or renamed.
pub fn sync_project(conn: &Connection, project_id: &str) -> Result<(), CommandError> {
    outbox::enqueue_unless_same(
        conn,
        PROJECT_FACTS,
        project_id,
        &project_facts(conn, project_id)?,
    )
    .map_err(storage)?;
    sync::wake();
    Ok(())
}

/// The wristband was deleted: the server frees its reservation.
pub fn delete_wristband(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    outbox::cancel(conn, WRISTBAND_FACTS, wristband_id).map_err(storage)?;
    outbox::enqueue(
        conn,
        DELETE_FACTS,
        wristband_id,
        &json!({ "wristbandId": wristband_id }),
    )
    .map_err(storage)?;
    sync::wake();
    Ok(())
}

/// The project (and its wristbands) was deleted.
pub fn delete_project(conn: &Connection, project_id: &str) -> Result<(), CommandError> {
    outbox::cancel(conn, PROJECT_FACTS, project_id).map_err(storage)?;
    outbox::enqueue(
        conn,
        DELETE_FACTS,
        project_id,
        &json!({ "projectId": project_id }),
    )
    .map_err(storage)?;
    sync::wake();
    Ok(())
}

/// Sends every project and wristband this PC holds (at start, after a
/// restore). A read-only view of another PC's project tells the server
/// nothing: it may be out of date.
pub fn sync_everything(conn: &Connection) -> Result<(), CommandError> {
    let ids = local_ids(conn)?;
    for (project, place) in &ids.projects {
        if *place != Place::ReadOnly {
            sync_project(conn, project)?;
        }
    }
    for (wristband, project) in &ids.wristbands {
        if ids.projects.get(project) != Some(&Place::ReadOnly) {
            sync_wristband(conn, wristband)?;
        }
    }
    Ok(())
}

/// How a project is on this PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Made here and never checked in: the server knows only its facts.
    Own,
    /// Checked out here; the server has its bundles.
    Held,
    /// A read-only view of a project another PC may hold.
    ReadOnly,
}

/// The projects (with how each is here) and the wristbands (with their
/// project) on this PC, to compare across a restore.
pub struct LocalIds {
    projects: BTreeMap<String, Place>,
    wristbands: BTreeMap<String, String>,
}

pub fn local_ids(conn: &Connection) -> Result<LocalIds, CommandError> {
    let projects = Projects::new(conn, &SystemClock);
    let mut places = BTreeMap::new();
    for project in projects.list_projects()? {
        let place = match sync::projects::get(conn, &project.id)? {
            Some(access) if !access.held => Place::ReadOnly,
            Some(access) if access.base_version > 0 => Place::Held,
            _ => Place::Own,
        };
        places.insert(project.id, place);
    }
    Ok(LocalIds {
        projects: places,
        wristbands: projects
            .list_wristbands(None)?
            .into_iter()
            .map(|wristband| (wristband.id, wristband.project_id))
            .collect(),
    })
}

/// The data was replaced (a restore): what is gone is deleted on the server,
/// and everything else is sent again. Only what this PC may change goes: a
/// wristband of a project it doesn't hold, or a project the server has
/// bundles of, is never deleted for everyone by a restore (a project held
/// here and gone stays checked out to this PC: Edit brings it back).
pub fn replaced(
    conn: &Connection,
    before: &LocalIds,
    after: &LocalIds,
) -> Result<(), CommandError> {
    for (id, project) in &before.wristbands {
        if after.wristbands.contains_key(id)
            || before.projects.get(project) == Some(&Place::ReadOnly)
        {
            continue;
        }
        delete_wristband(conn, id)?;
    }
    for (id, place) in &before.projects {
        if after.projects.contains_key(id) {
            continue;
        }
        if *place == Place::Own {
            delete_project(conn, id)?;
        } else {
            startup::log(&format!(
                "Project {id} is not in the restored data; it stays on the server"
            ));
        }
    }
    sync_everything(conn)
}

/// A Generate run is about to take sheets: until [`finish_run`], it counts
/// as unfinished, so a crash gives its sheets back at the next start.
pub fn begin_run(state: &AppState, wristband_id: &str, run_key: &str) -> Result<(), CommandError> {
    state
        .lock_db()?
        .execute(
            "INSERT OR REPLACE INTO sync_pending_takes (run_key, wristband_id, started_at_ms)
             VALUES (?1, ?2, ?3)",
            params![run_key, wristband_id, SystemClock.now_unix_ms()],
        )
        .map_err(storage)?;
    Ok(())
}

/// The run's files are published: its sheets stay taken.
pub fn finish_run(state: &AppState, run_key: &str) {
    let removed = state.lock_db().map(|conn| {
        conn.execute(
            "DELETE FROM sync_pending_takes WHERE run_key = ?1",
            [run_key],
        )
    });
    if !matches!(removed, Ok(Ok(_))) {
        startup::log(&format!("Couldn't close run {run_key}"));
    }
}

/// The run printed nothing: its sheets go back now, or as soon as the
/// server can be reached. Never call it while holding the database lock.
pub fn return_run(state: &AppState, run_key: &str) {
    if let Err(error) = return_sheets(state, run_key) {
        startup::log(&format!(
            "Couldn't return the sheets of run {run_key} yet; queued: {error}"
        ));
        queue_return(state, run_key);
    } else {
        finish_run(state, run_key);
    }
}

/// Queues the return of a run's sheets and closes the run, together.
fn queue_return(state: &AppState, run_key: &str) {
    let queued = state.lock_db().and_then(|conn| {
        let tx = conn.unchecked_transaction().map_err(storage)?;
        outbox::enqueue(
            &tx,
            PRODUCTION_RETURN,
            &format!("run:{run_key}"),
            &json!({ "runKey": run_key }),
        )
        .map_err(storage)?;
        tx.execute(
            "DELETE FROM sync_pending_takes WHERE run_key = ?1",
            [run_key],
        )
        .map_err(storage)?;
        tx.commit().map_err(storage)?;
        Ok(())
    });
    match queued {
        Ok(()) => sync::wake(),
        Err(error) => startup::log(&format!(
            "Couldn't queue the return of run {run_key}: {error}"
        )),
    }
}

/// At start: runs cut off between taking and publishing never printed, so
/// their sheets go back (queued, then sent with the rest).
pub fn return_unfinished_runs(state: &AppState) {
    let keys: Vec<String> = state
        .lock_db()
        .ok()
        .and_then(|conn| {
            let mut statement = conn
                .prepare("SELECT run_key FROM sync_pending_takes ORDER BY started_at_ms")
                .ok()?;
            statement
                .query_map([], |row| row.get(0))
                .ok()?
                .collect::<Result<_, _>>()
                .ok()
        })
        .unwrap_or_default();
    for key in keys {
        // An offline run whose report is still waiting never printed: the
        // report goes. Otherwise the sheets are given back.
        let dropped = state.lock_db().and_then(|conn| {
            let tx = conn.unchecked_transaction().map_err(storage)?;
            drop_event_or_return(&tx, &key)?;
            tx.execute("DELETE FROM sync_pending_takes WHERE run_key = ?1", [&key])
                .map_err(storage)?;
            tx.commit().map_err(storage)?;
            Ok(())
        });
        if let Err(error) = dropped {
            startup::log(&format!("Couldn't close the unfinished run {key}: {error}"));
        }
    }
}

/// Hub stage 3 kept its queue in `server-queue.json`: the sheets it still had
/// to give back move to the outbox, and the file goes. (Facts in it are sent
/// again at every start anyway.)
pub fn import_old_queue(state: &AppState) {
    let path = state.data_dir.join("server-queue.json");
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let queue: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let keys: Vec<String> = ["returns", "open_runs"]
        .iter()
        .filter_map(|name| queue[name].as_array())
        .flatten()
        .filter_map(|key| key.as_str().map(str::to_owned))
        .collect();
    let moved = state.lock_db().and_then(|conn| {
        let tx = conn.unchecked_transaction().map_err(storage)?;
        for key in &keys {
            outbox::enqueue(
                &tx,
                PRODUCTION_RETURN,
                &format!("run:{key}"),
                &json!({ "runKey": key }),
            )
            .map_err(storage)?;
        }
        tx.commit().map_err(storage)?;
        Ok(())
    });
    match moved {
        Ok(()) => {
            let _ = std::fs::remove_file(&path);
        }
        Err(error) => startup::log(&format!("Couldn't move the old server queue: {error}")),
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

/// The command and arguments that send an outbox item.
pub(crate) fn request_of(item: &outbox::Item) -> Option<&'static str> {
    Some(match item.kind.as_str() {
        PROJECT_FACTS => "studio_project_facts",
        WRISTBAND_FACTS => "studio_wristband_facts",
        DELETE_FACTS => "studio_delete_facts",
        PRODUCTION_RETURN => "production_return",
        PRODUCTION_EVENT => "production_event",
        CODES_RETIRE => "codes_retire",
        _ => return None,
    })
}
