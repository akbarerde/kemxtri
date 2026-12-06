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
use kemxtri_export::{Exports, RunDto, ScopeDto};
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

/// The API version this app speaks (`@kemxtri/auth-client/session` has the same).
const API_VERSION: u64 = 1;
const TIMEOUT: Duration = Duration::from_secs(30);
const PING_TIMEOUT: Duration = Duration::from_secs(4);
/// A bundle can be big and the line slow.
const TRANSFER_TIMEOUT: Duration = Duration::from_secs(900);

/// Reaching the server, signed in as the person using this PC.
pub(crate) struct Link {
    base_url: String,
    token: String,
    device_id: String,
    version_ok: AtomicBool,
}

#[cfg(test)]
pub(crate) fn fixture_link(base_url: String, token: String, device_id: String) -> Link {
    assert!(base_url.starts_with("http://127.0.0.1:"));
    Link {
        base_url,
        token,
        device_id,
        version_ok: AtomicBool::new(false),
    }
}

impl Link {
    pub(crate) fn open(state: &AppState) -> Result<Self, CommandError> {
        let base_url = session::server_url(&state.data_dir, state.default_server_url);
        let token = session::get_session(&state.keychain_id, &base_url)
            .ok()
            .flatten()
            .ok_or_else(signed_out)?;
        Ok(Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            version_ok: AtomicBool::new(false),
            token,
            device_id: session::device_id(&state.data_dir),
        })
    }

    pub(crate) fn device_id(&self) -> &str {
        &self.device_id
    }

    /// Each sync pass or interactive operation checks its own connection.
    /// Losing it invalidates the check even when the same link is retried.
    fn ensure_current(&self) -> Result<(), Failure> {
        if self.version_ok.load(Ordering::Relaxed) {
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
            .map_err(|_| self.offline())?;
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| self.offline())?;
        if body["apiVersion"].as_u64() == Some(API_VERSION) {
            self.version_ok.store(true, Ordering::Relaxed);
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
        let namespace = outbox::request_namespace(key);
        self.attempt_path(
            &format!("/api/v1/{namespace}/{command}"),
            args,
            key,
            TIMEOUT,
        )
    }

    pub(crate) fn retirement_proof(&self, args: Value) -> Result<String, Failure> {
        self.attempt_path("/api/v1/studio/retirement-proof", args, None, PING_TIMEOUT)?
            .get("generationProof")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| self.offline())
    }

    pub(crate) fn registration_receipt(
        &self,
        command: &str,
        args: Value,
        key: &str,
    ) -> Result<Value, Failure> {
        self.attempt_path(
            &format!("/api/v1/studio/registration-receipts/{command}"),
            args,
            Some(key),
            TIMEOUT,
        )
    }

    pub(crate) fn legacy_retirement_replay(
        &self,
        args: Value,
        key: &str,
    ) -> Result<Value, Failure> {
        self.attempt_path(
            "/api/v1/studio/legacy-retirement/codes_retire",
            args,
            Some(key),
            TIMEOUT,
        )
    }

    fn registration_origin(&self) -> Result<Value, Failure> {
        let identity = self.attempt("whoami", json!({}), None)?;
        let Some(user) = identity["userId"].as_str() else {
            return Err(self.offline());
        };
        Ok(json!({"server": self.base_url, "user": user, "device": self.device_id}))
    }

    pub(crate) fn guard_registration_origin(&self, origin: &Value) -> Result<(), Failure> {
        if origin["server"] != self.base_url
            || origin["device"] != self.device_id
            || *origin != self.registration_origin()?
        {
            return Err(Failure::Locked(signed_out()));
        }
        Ok(())
    }

    fn attempt_path(
        &self,
        path: &str,
        args: Value,
        key: Option<&str>,
        timeout: Duration,
    ) -> Result<Value, Failure> {
        self.ensure_current()?;
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .http_status_as_error(false)
            .build()
            .into();
        let mut request = agent
            .post(format!("{}{path}", self.base_url))
            .header("authorization", format!("Bearer {}", self.token))
            .header("x-device-id", &self.device_id);
        if let Some(key) = key {
            request = request.header("idempotency-key", key);
        }
        let mut response = request
            .content_type("application/json")
            .send(args.to_string())
            .map_err(|_| self.offline())?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| self.offline())?;
        if path.starts_with("/api/v1/studio/")
            && status == 404
            && body["text"]["key"]
                .as_str()
                .is_none_or(|key| key == "error.rpc.unknown")
        {
            return Err(self.offline());
        }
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
        let mut response = request.send(file).map_err(|_| self.offline())?;
        let status = response.status().as_u16();
        let body: Value = response
            .body_mut()
            .read_json()
            .map_err(|_| self.offline())?;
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
            .map_err(|_| self.offline())?;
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
        let broken = |_| self.offline();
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
            return Err(self.offline());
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

impl Link {
    fn offline(&self) -> Failure {
        self.version_ok.store(false, Ordering::Relaxed);
        Failure::Retry(connect_error())
    }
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
        let conn = state.lock_db()?;
        let tx = conn.unchecked_transaction()?;
        spend_reserved(&tx, wristband_id, i64::from(sheets), run_key, None)?;
        tx.commit()?;
    }
    Ok(taken)
}

/// Retire the report and its share of the offline allowance together. A
/// crash or rollback leaves the same report to retry with its original key.
pub(crate) fn finish_production_event(
    conn: &Connection,
    item: &outbox::Item,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    let removed = tx.execute(
        "DELETE FROM sync_outbox WHERE id = ?1 AND key = ?2 AND retries = ?3",
        params![item.id, item.key, item.retries],
    )?;
    if removed != 0
        && let (Some(sheets), Some(run_key)) =
            (item.body["sheets"].as_i64(), item.body["runKey"].as_str())
    {
        let coverage = report_reservation_coverage(&tx, item)?;
        spend_reserved(&tx, &item.scope, sheets, run_key, coverage)?;
    }
    tx.commit()
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ReservationCoverage {
    exports: BTreeSet<String>,
    printed_through: Option<u64>,
}

impl ReservationCoverage {
    fn for_run(run: &RunDto) -> Self {
        Self {
            exports: BTreeSet::from([run.id.clone()]),
            printed_through: (run.scope != ScopeDto::Reprint).then_some(u64::from(run.last_row)),
        }
    }

    fn exports(facts: &Value) -> BTreeSet<String> {
        facts["exportRuns"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|run| run["id"].as_str().map(str::to_owned))
            .collect()
    }

    fn covers(&self, facts: &Value, exports: &BTreeSet<String>) -> bool {
        self.exports.is_subset(exports)
            && self.printed_through.is_none_or(|required| {
                facts["exportLocked"] == true
                    && facts["printedLastRow"]
                        .as_u64()
                        .is_some_and(|row| row >= required)
            })
    }
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct ReservationDebits {
    revision: String,
    runs: BTreeMap<String, Option<ReservationCoverage>>,
}

impl ReservationDebits {
    fn decode(raw: &str) -> rusqlite::Result<Self> {
        serde_json::from_str(raw).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })
    }

    fn load(conn: &Connection, wristband: &str) -> rusqlite::Result<Self> {
        conn.query_row(
            "SELECT value FROM system_settings WHERE key = 'studio.reservationFacts:' || ?1",
            [wristband],
            |row| Self::decode(row.get_ref(0)?.as_str()?),
        )
        .optional()
        .map(Option::unwrap_or_default)
    }

    fn save(mut self, conn: &Connection, wristband: &str) -> rusqlite::Result<()> {
        if self.runs.is_empty() {
            conn.execute(
                "DELETE FROM system_settings WHERE key = 'studio.reservationFacts:' || ?1",
                [wristband],
            )?;
        } else {
            self.revision = uuid::Uuid::new_v4().to_string();
            conn.execute(
                "INSERT OR REPLACE INTO system_settings (key, value) VALUES ('studio.reservationFacts:' || ?1, ?2)",
                params![wristband, json!(self).to_string()],
            )?;
        }
        Ok(())
    }

    fn covers(&self, facts: &Value) -> bool {
        let exports = ReservationCoverage::exports(facts);
        !self.runs.is_empty()
            && self.runs.values().all(|coverage| {
                coverage
                    .as_ref()
                    .is_some_and(|coverage| coverage.covers(facts, &exports))
            })
    }
}

fn report_reservation_coverage(
    conn: &Connection,
    item: &outbox::Item,
) -> rusqlite::Result<Option<ReservationCoverage>> {
    if let Some(coverage) = item.body.get("queueReservationExport") {
        return Ok(serde_json::from_value(coverage.clone()).ok());
    }
    // Released Studio did not include an export ID in the report. Use the
    // original queued facts after it when available, never newly read SQLite.
    let facts: Option<String> = conn
        .query_row(
            "SELECT body FROM sync_outbox WHERE scope = ?1 AND kind = 'wristbandFacts' AND id > ?2
         AND substr(key, 15, 1) <> '4' ORDER BY id LIMIT 1",
            params![item.scope, item.id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(facts
        .and_then(|body| serde_json::from_str::<Value>(&body).ok())
        .and_then(|facts| {
            let exports = ReservationCoverage::exports(&facts);
            (!exports.is_empty()).then(|| ReservationCoverage {
                exports,
                printed_through: facts["printedLastRow"].as_u64(),
            })
        }))
}

fn spend_reserved(
    conn: &Connection,
    wristband: &str,
    sheets: i64,
    run_key: &str,
    coverage: Option<ReservationCoverage>,
) -> rusqlite::Result<()> {
    let mut debits = ReservationDebits::load(conn, wristband)?;
    let std::collections::btree_map::Entry::Vacant(entry) = debits.runs.entry(run_key.to_owned())
    else {
        return Ok(());
    };
    entry.insert(coverage);
    conn.execute(
        "UPDATE sync_reserved SET sheets = MAX(sheets - ?2, 0) WHERE wristband_id = ?1",
        params![wristband, sheets],
    )?;
    debits.save(conn, wristband)
}

pub(crate) fn has_reservation_coverage(
    conn: &Connection,
    wristband: &str,
) -> Result<bool, CommandError> {
    Ok(ReservationDebits::load(conn, wristband)?.covers(&wristband_facts(conn, wristband)?))
}

/// Capture the current debit before sending the facts that include it. A
/// newer debit may commit while the older request is on its way to Core.
pub(crate) fn reservation_checkpoint(
    conn: &Connection,
    wristband: &str,
    body: &Value,
) -> Result<Option<String>, CommandError> {
    let debits: Option<ReservationDebits> = conn
        .query_row(
            "SELECT value FROM system_settings WHERE key = 'studio.reservationFacts:' || ?1
         AND EXISTS (SELECT 1 FROM projects_wristbands WHERE id = ?1)
         AND NOT EXISTS (SELECT 1 FROM sync_pending_takes WHERE wristband_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM sync_outbox WHERE scope = ?1 AND kind = 'productionEvent')",
            [wristband],
            |row| ReservationDebits::decode(row.get_ref(0)?.as_str()?),
        )
        .optional()?;
    if let Some(debits) = debits
        && debits.covers(body)
        && wristband_facts(conn, wristband)? == *body
    {
        return Ok(Some(debits.revision));
    }
    Ok(None)
}

pub(crate) fn finish_wristband_facts(
    conn: &Connection,
    item: &outbox::Item,
    checkpoint: &str,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    outbox::sent(&tx, item.id)?;
    tx.execute(
        "DELETE FROM system_settings WHERE key = 'studio.reservationFacts:' || ?1 AND json_extract(value, '$.revision') = ?2",
        params![item.scope, checkpoint],
    )?;
    tx.commit()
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
/// transaction as the deletion, sent with the rest.
pub fn retire_codes(
    conn: &Connection,
    wristband_id: &str,
    project_id: &str,
    delete_root: &str,
) -> Result<(), CommandError> {
    outbox::enqueue(
        conn,
        CODES_RETIRE,
        wristband_id,
        &json!({
            "wristbandId": wristband_id, "queueProjectId": project_id,
            "sourceProjectId": project_id, "deleteRoot": delete_root, "codes": null,
        }),
    )
    .map_err(storage)?;
    sync::wake();
    Ok(())
}

pub(crate) fn queue_retirement(
    conn: &Connection,
    wristband_id: &str,
    codes: Option<&[String]>,
    mut link: Option<&Link>,
) -> Result<(), CommandError> {
    let project: Option<String> = conn
        .query_row(
            "SELECT project_id FROM projects_wristbands WHERE id = ?1
         UNION ALL SELECT project_id FROM dataset_issued_codes WHERE wristband_id = ?1 LIMIT 1",
            [wristband_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(storage)?;
    match codes {
        None => outbox::enqueue(
            conn,
            CODES_RETIRE,
            wristband_id,
            &json!({ "wristbandId": wristband_id, "projectId": project, "codes": null }),
        )
        .map_err(storage)?,
        Some(codes) => {
            for chunk in codes.chunks(CODES_PER_CALL) {
                let mut body =
                    json!({ "wristbandId": wristband_id, "projectId": project, "codes": chunk });
                // Only capture a proof while selecting the retirement, never during delivery.
                if let Some(server) = link {
                    match server.retirement_proof(body.clone()) {
                        Ok(proof) => body["generationProof"] = Value::String(proof),
                        Err(_) => link = None,
                    }
                }
                outbox::enqueue(conn, CODES_RETIRE, wristband_id, &body).map_err(storage)?;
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
/// roll back, the sync loop recovers receipts from the durable intent journal
/// and retires the unused generations. Use [`Self::commit`] to mark a successful
/// local edit in the same SQLite transaction.
pub struct ServerRegistry<'a> {
    state: &'a AppState,
    conn: &'a Connection,
    operation: String,
    link: std::cell::OnceCell<Link>,
    origin: std::cell::OnceCell<Value>,
    recorded: std::cell::Cell<bool>,
}

impl<'a> ServerRegistry<'a> {
    pub fn new(state: &'a AppState, conn: &'a Connection) -> Self {
        Self {
            state,
            conn,
            operation: uuid::Uuid::new_v4().to_string(),
            link: Default::default(),
            origin: Default::default(),
            recorded: Default::default(),
        }
    }

    /// The change went through: the codes it registered are in use.
    pub fn commit(&self, tx: rusqlite::Transaction<'_>) -> Result<(), CommandError> {
        if self.recorded.get() {
            sync::registrations::mark_committed(&tx, &self.operation)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn register_with_receipt(&self, command: &str, request: Value) -> Result<Value, Failure> {
        let wristband = request["wristbandId"].as_str().unwrap_or_default();
        if outbox::unsettled_wristband_facts(self.conn, wristband)
            .map_err(|error| Failure::Retry(storage(error)))?
        {
            return Err(Failure::Refused(CommandError::conflict(
                "wristbandId",
                Message::new("error.studio.wristbandSyncInFlight"),
            )));
        }
        if self.link.get().is_none() {
            let _ = self
                .link
                .set(Link::open(self.state).map_err(Failure::Retry)?);
        }
        let link = self.link.get().expect("registration link initialized");
        if self.origin.get().is_none() {
            let _ = self.origin.set(link.registration_origin()?);
        }
        let origin = self.origin.get().expect("registration origin initialized");
        let key = uuid::Uuid::new_v4().to_string();
        sync::registrations::record(
            &self.state.data_dir,
            &self.operation,
            &key,
            origin,
            command,
            &request,
        )
        .map_err(Failure::Retry)?;
        self.recorded.set(true);
        link.attempt_path(
            &format!("/api/v1/studio/registrations/{command}"),
            request,
            Some(&key),
            TIMEOUT,
        )
    }
}

fn latest_registration_receipts(mut receipts: Vec<Value>) -> Vec<Value> {
    let mut seen = BTreeSet::new();
    receipts.reverse();
    receipts.retain_mut(|receipt| {
        let Some(wristband) = receipt["wristbandId"].as_str() else {
            return false;
        };
        let Some(codes) = receipt["codes"].as_array() else {
            return false;
        };
        let keep = codes
            .iter()
            .filter_map(Value::as_str)
            .filter(|code| !seen.insert((wristband.to_owned(), (*code).to_owned())))
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if keep.len() == codes.len() {
            return false;
        }
        if !keep.is_empty() {
            receipt["keepCodes"] = json!(keep);
        }
        true
    });
    receipts.reverse();
    receipts
}

impl Drop for ServerRegistry<'_> {
    fn drop(&mut self) {
        if self.recorded.get() {
            sync::wake();
        }
    }
}

#[cfg(test)]
pub(crate) fn fixture_register(
    state: &AppState,
    conn: &Connection,
    link: Link,
    request: Value,
) -> Result<Value, Failure> {
    let registry = ServerRegistry::new(state, conn);
    let _ = registry.link.set(link);
    registry.register_with_receipt("codes_register", request)
}

pub(crate) fn recover_registration(link: &Link, group: &Value) -> Result<Value, Failure> {
    link.guard_registration_origin(&group["origin"])?;
    let attempts = group["attempts"].as_array().ok_or_else(|| link.offline())?;
    let mut receipts = Vec::new();
    for attempt in attempts {
        let reply = registration_attempt_receipt(link, attempt)?;
        let batch = reply["rollbackRetirements"]
            .as_array()
            .ok_or_else(|| link.offline())?;
        receipts.extend(batch.iter().cloned());
    }
    Ok(Value::Array(latest_registration_receipts(receipts)))
}

fn registration_attempt_receipt(link: &Link, attempt: &Value) -> Result<Value, Failure> {
    let command = match attempt["command"].as_str() {
        Some(command @ ("codes_register" | "codes_reserve_range")) => command,
        _ => {
            return Err(Failure::Refused(CommandError::validation(
                "command",
                Message::new("error.rpc.unknown"),
            )));
        }
    };
    let Some(key) = attempt["key"].as_str() else {
        return Err(Failure::Refused(CommandError::validation(
            "idempotencyKey",
            Message::new("error.rpc.idempotencyConflict"),
        )));
    };
    link.registration_receipt(command, attempt["request"].clone(), key)
}

impl kemxtri_dataset::CodeRegistry for ServerRegistry<'_> {
    fn reserve_range(
        &self,
        wristband_id: &str,
        project_id: &str,
        codes: &[String],
    ) -> Result<(), kemxtri_dataset::RegistryError> {
        use kemxtri_dataset::RegistryError;
        match self.register_with_receipt(
            "codes_reserve_range",
            json!({
                "wristbandId": wristband_id, "projectId": project_id, "codes": codes,
                "captureRetirementProof": true,
            }),
        ) {
            Ok(_) => Ok(()),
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
        let mut taken = Vec::new();
        for chunk in codes.chunks(CODES_PER_CALL) {
            let reply = self
                .register_with_receipt(
                    "codes_register",
                    json!({
                        "wristbandId": wristband_id,
                        "projectId": project_id,
                        "source": source,
                        "codes": chunk,
                        "captureRetirementProof": true,
                    }),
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
        let link = codes
            .filter(|codes| !codes.is_empty())
            .and_then(|_| Link::open(self.state).ok());
        queue_retirement(self.conn, wristband_id, codes, link.as_ref())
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
fn record_offline_run(
    conn: &Connection,
    wristband_id: &str,
    run_key: &str,
    event: &Value,
) -> Result<(), CommandError> {
    outbox::enqueue(conn, PRODUCTION_EVENT, wristband_id, event).map_err(storage)?;
    record_pending_run(
        conn,
        wristband_id,
        run_key,
        event["queueProjectId"].as_str(),
    )?;
    sync::wake();
    Ok(())
}

pub(crate) fn bind_reservation_export(
    conn: &Connection,
    run_key: &str,
    run: &RunDto,
    offline_event: Option<&Value>,
) -> Result<(), CommandError> {
    let coverage = ReservationCoverage::for_run(run);
    if let Some(event) = offline_event {
        let mut report = event.clone();
        report["queueReservationExport"] = json!(coverage);
        record_offline_run(conn, &run.wristband_id, run_key, &report)?;
    } else {
        let mut debits = ReservationDebits::load(conn, &run.wristband_id)?;
        if let Some(entry) = debits.runs.get_mut(run_key) {
            *entry = Some(coverage);
            debits.save(conn, &run.wristband_id)?;
        }
    }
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
            if should_return_unfinished(&tx, run_key)? {
                drop_event_or_return(&tx, run_key)?;
            }
            clear_pending_run(&tx, run_key)?;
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
    let project_id = return_project(conn, run_key)?;
    let reports: Vec<(i64, bool)> = {
        let mut statement = conn
            .prepare(
                "SELECT id, substr(key, 15, 1) <> '4' OR attempts > 0
                            OR coalesce(json_extract(body, '$.deliveryStarted'), 0) = 1
                 FROM sync_outbox WHERE kind = ?1
                 AND json_extract(body, '$.runKey') = ?2",
            )
            .map_err(storage)?;
        statement
            .query_map(params![PRODUCTION_EVENT, run_key], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)?
    };
    let in_flight = outbox::in_flight();
    let mut needs_return = reports.is_empty();
    let mut paired = false;
    for (id, sent) in reports {
        if sent || Some(id) == in_flight {
            // Keep the historical report and key until the return settles.
            // Its original report must never be sent after local cancellation.
            conn.execute(
                "UPDATE sync_outbox SET body = json_set(body, '$.returnPending', 1) WHERE id = ?1",
                [id],
            )?;
            needs_return = true;
            paired = true;
        } else {
            outbox::sent(conn, id)?;
        }
    }
    if needs_return {
        enqueue_return(conn, run_key, project_id.as_deref(), paired)?;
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
/// Queue a destructive Studio delete and return the root its bulk retirement
/// must present. An unavailable proof stays missing so Core can open review.
pub(crate) fn queue_paired_delete(
    conn: &Connection,
    wristband: &str,
    project: &str,
    link: Option<&Link>,
) -> Result<String, CommandError> {
    let root = uuid::Uuid::new_v4().to_string();
    let mut body = json!({
        "wristbandId": wristband, "sourceProjectId": project, "deleteRoot": root,
    });
    if let Some(link) = link
        && let Ok(reply) = link.attempt_path(
            "/api/v1/studio/wristband-delete-proof",
            body.clone(),
            None,
            PING_TIMEOUT,
        )
        && let Some(proof) = reply["generationProof"].as_str()
    {
        body["generationProof"] = json!(proof);
    }
    // Core derives the authoritative root from the idempotency key.
    body.as_object_mut()
        .expect("delete payload is an object")
        .remove("deleteRoot");
    body["queueProjectId"] = json!(project);
    outbox::cancel(conn, WRISTBAND_FACTS, wristband)?;
    outbox::enqueue_with_key(conn, &root, DELETE_FACTS, wristband, &body)?;
    sync::wake();
    Ok(root)
}

/// Remove the project only after its originating wristband operations settle.
pub(crate) fn queue_project_delete(
    conn: &Connection,
    project_id: &str,
    dependencies: BTreeMap<String, String>,
    link: Option<&Link>,
) -> Result<(), CommandError> {
    let root = uuid::Uuid::new_v4().to_string();
    let mut body = json!({
        "projectId": project_id, "deleteRoot": root, "deleteDependencies": dependencies,
    });
    if let Some(link) = link
        && let Ok(reply) = link.attempt_path(
            "/api/v1/studio/project-delete-proof",
            body.clone(),
            None,
            PING_TIMEOUT,
        )
        && let Some(proof) = reply["generationProof"].as_str()
    {
        body["generationProof"] = json!(proof);
    }
    body.as_object_mut()
        .expect("delete payload is an object")
        .remove("deleteRoot");
    outbox::cancel(conn, PROJECT_FACTS, project_id).map_err(storage)?;
    outbox::enqueue_with_key(conn, &root, DELETE_FACTS, project_id, &body)?;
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
pub(crate) fn replaced(
    conn: &Connection,
    before: &LocalIds,
    after: &LocalIds,
    link: Option<&Link>,
) -> Result<(), CommandError> {
    replace_delete_intents(
        conn,
        after.projects.keys().map(String::as_str).collect(),
        after.wristbands.keys().map(String::as_str).collect(),
    )?;
    let mut dependencies: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
    for (id, project) in &before.wristbands {
        if after.wristbands.contains_key(id)
            || before.projects.get(project) == Some(&Place::ReadOnly)
        {
            continue;
        }
        let root = queue_paired_delete(conn, id, project, link)?;
        dependencies
            .entry(project)
            .or_default()
            .insert(id.clone(), root);
    }
    for (id, place) in &before.projects {
        if after.projects.contains_key(id) {
            continue;
        }
        if *place == Place::Own {
            queue_project_delete(
                conn,
                id,
                dependencies.remove(id.as_str()).unwrap_or_default(),
                link,
            )?;
        } else {
            startup::log(&format!(
                "Project {id} is not in the restored data; it stays on the server"
            ));
        }
    }
    sync_everything(conn)
}

pub(crate) fn replace_delete_intents(
    conn: &Connection,
    projects: BTreeSet<&str>,
    bands: BTreeSet<&str>,
) -> Result<(), CommandError> {
    if !outbox::cancel_replaced_deletes(conn, &projects, &bands)? {
        return Err(CommandError::conflict(
            "project",
            Message::new("error.studio.deletePending"),
        ));
    }
    Ok(())
}

/// A Generate run is about to take sheets: until [`finish_run`], it counts
/// as unfinished, so a crash gives its sheets back at the next start.
pub fn begin_run(
    state: &AppState,
    wristband_id: &str,
    run_key: &str,
    project_id: &str,
    offline: bool,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    guard_run_project(&tx, wristband_id, project_id)?;
    let publication_pending: bool = tx.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM sync_pending_takes t
            JOIN system_settings p ON p.key = 'studio.runProject:' || t.run_key
            JOIN system_settings f ON f.key = 'studio.runPublication:' || t.run_key
            WHERE p.value = ?1
         )",
        [project_id],
        |row| row.get(0),
    )?;
    if publication_pending {
        return Err(CommandError::conflict(
            "projectId",
            Message::new("error.studio.publishPending"),
        ));
    }
    record_pending_run(&tx, wristband_id, run_key, Some(project_id))?;
    tx.execute(
        "INSERT INTO system_settings (key, value) VALUES ('studio.runMode:' || ?1, ?2)",
        params![run_key, if offline { "offline" } else { "online" }],
    )?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn guard_run_project(
    conn: &Connection,
    wristband_id: &str,
    project_id: &str,
) -> Result<(), CommandError> {
    if Projects::new(conn, &SystemClock)
        .get_wristband(wristband_id)?
        .project_id
        != project_id
    {
        return Err(CommandError::conflict(
            "wristbandId",
            Message::new("error.studio.changedDuringCheckIn"),
        ));
    }
    sync::projects::edit(conn, project_id)
}

fn record_pending_run(
    conn: &Connection,
    wristband_id: &str,
    run_key: &str,
    project: Option<&str>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO sync_pending_takes (run_key, wristband_id, started_at_ms)
         VALUES (?1, ?2, ?3)",
        params![run_key, wristband_id, SystemClock.now_unix_ms()],
    )?;
    if let Some(project) = project {
        conn.execute(
            "INSERT OR REPLACE INTO system_settings (key, value) VALUES ('studio.runProject:' || ?1, ?2)",
            params![run_key, project],
        )?;
    }
    Ok(())
}

fn clear_pending_run(conn: &Connection, run_key: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM sync_pending_takes WHERE run_key = ?1",
        [run_key],
    )?;
    conn.execute(
        "DELETE FROM system_settings WHERE key IN (
            'studio.runProject:' || ?1, 'studio.runMode:' || ?1, 'studio.runPublication:' || ?1
         )",
        [run_key],
    )?;
    Ok(())
}

/// A confirmed return closes an unpublished run and its local allowance hold.
fn finish_returned_run(state: &AppState, run_key: &str) {
    let removed = state.lock_db().and_then(|conn| {
        let tx = conn.unchecked_transaction()?;
        settle_returned_debit(&tx, run_key)?;
        clear_pending_run(&tx, run_key)?;
        tx.commit()?;
        Ok(())
    });
    if removed.is_err() {
        startup::log(&format!("Couldn't close run {run_key}"));
    } else {
        sync::wake();
    }
}

pub(crate) fn settle_returned_debit(conn: &Connection, run_key: &str) -> rusqlite::Result<()> {
    let stored: Option<(String, String)> = conn.query_row(
        "SELECT substr(s.key, length('studio.reservationFacts:') + 1), s.value
         FROM system_settings s JOIN json_each(CASE WHEN json_valid(s.value) THEN s.value ELSE '{}' END, '$.runs') d
         WHERE s.key GLOB 'studio.reservationFacts:*' AND d.key = ?1",
        [run_key], |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?;
    if let Some((wristband, raw)) = stored {
        let mut debits = ReservationDebits::decode(&raw)?;
        debits.runs.remove(run_key);
        debits.save(conn, &wristband)?;
    }
    Ok(())
}

pub(crate) fn record_publication(
    conn: &Connection,
    run_key: &str,
    publication: &crate::workflows::generate::Publication,
) -> Result<(), CommandError> {
    let body = serde_json::to_string(publication)
        .map_err(|error| CommandError::database(error.to_string()))?;
    conn.execute(
        "INSERT INTO system_settings (key, value) VALUES ('studio.runPublication:' || ?1, ?2)",
        params![run_key, body],
    )?;
    Ok(())
}

pub(crate) fn finish_publication(conn: &Connection, run_key: &str) -> Result<(), CommandError> {
    let tx = conn.unchecked_transaction()?;
    clear_pending_run(&tx, run_key)?;
    tx.commit()?;
    sync::wake();
    Ok(())
}

fn pending_publications(conn: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    let mut statement = conn.prepare(
        "SELECT t.run_key, s.value FROM sync_pending_takes t
         JOIN system_settings s ON s.key = 'studio.runPublication:' || t.run_key
         ORDER BY t.started_at_ms",
    )?;
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

pub(crate) fn publication_pending() -> CommandError {
    CommandError::conflict("output", Message::new("error.studio.publicationPending"))
}

pub(crate) fn guard_publications(
    conn: &Connection,
    wristband: Option<&str>,
    project: &str,
) -> Result<(), CommandError> {
    let active: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sync_pending_takes t
         LEFT JOIN projects_wristbands w ON w.id = t.wristband_id
         LEFT JOIN system_settings s ON s.key = 'studio.runProject:' || t.run_key
         WHERE (w.project_id = ?1 OR s.value = ?1) AND (?2 IS NULL OR t.wristband_id = ?2))",
        params![project, wristband],
        |row| row.get(0),
    )?;
    if active {
        return Err(publication_pending());
    }
    Ok(())
}

pub(crate) fn guard_publications_restore(
    current: &Connection,
    staged: &Connection,
) -> Result<(), CommandError> {
    for (_, body) in pending_publications(current)? {
        let publication = serde_json::from_str::<crate::workflows::generate::Publication>(&body)
            .map_err(|_| publication_pending())?;
        publication.validate(staged)?;
    }
    let mut statement = current.prepare(
        "SELECT substr(key, length('studio.reservationFacts:') + 1), value
         FROM system_settings WHERE key GLOB 'studio.reservationFacts:*'",
    )?;
    for pending in statement.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })? {
        let (wristband, raw) = pending?;
        let retained: bool = staged.query_row(
            "SELECT EXISTS (SELECT 1 FROM projects_wristbands WHERE id = ?1)",
            [&wristband],
            |row| row.get(0),
        )?;
        if retained {
            let staged_facts = wristband_facts(staged, &wristband)?;
            if !ReservationDebits::decode(&raw)?.covers(&staged_facts)
                && !wristband_facts(current, &wristband).is_ok_and(|facts| facts == staged_facts)
            {
                return Err(reservation_facts_pending());
            }
        }
    }
    Ok(())
}

fn reservation_facts_pending() -> CommandError {
    CommandError::conflict(
        "wristband",
        Message::new("error.studio.reservationFactsPending"),
    )
}

pub(crate) fn guard_reservation_unlock(
    conn: &Connection,
    wristband: &str,
) -> Result<(), CommandError> {
    if ReservationDebits::load(conn, wristband)?
        .runs
        .values()
        .flatten()
        .any(|coverage| coverage.printed_through.is_some())
    {
        return Err(reservation_facts_pending());
    }
    Ok(())
}

/// A journaled publication has committed its local run. Finish it or keep
/// its checkout and charge pending while the original output is unavailable.
pub(crate) fn recover_publications(state: &AppState) {
    let recovered = state.lock_db().and_then(|conn| {
        let pending = pending_publications(&conn)?;
        for (key, body) in pending {
            let published = serde_json::from_str::<crate::workflows::generate::Publication>(&body)
                .map_err(|error| CommandError::database(error.to_string()))
                .and_then(|publication| publication.publish(&conn));
            if published.is_ok() {
                finish_publication(&conn, &key)?;
            }
        }
        Ok(())
    });
    if recovered.is_err() {
        startup::log("Couldn't recover pending Generate output");
    }
}

/// The run printed nothing: its sheets go back now, or as soon as the
/// server can be reached. Never call it while holding the database lock.
pub fn return_run(state: &AppState, run_key: &str, project_id: &str) {
    if let Err(error) = return_sheets(state, run_key) {
        startup::log(&format!(
            "Couldn't return the sheets of run {run_key} yet; queued: {error}"
        ));
        queue_return(state, run_key, project_id);
    } else {
        finish_returned_run(state, run_key);
    }
}

/// Queues the return of a run's sheets and closes the run, together.
fn queue_return(state: &AppState, run_key: &str, project_id: &str) {
    let queued = state.lock_db().and_then(|conn| {
        let tx = conn.unchecked_transaction().map_err(storage)?;
        enqueue_return(&tx, run_key, Some(project_id), false)?;
        clear_pending_run(&tx, run_key)?;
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

fn return_project(conn: &Connection, run_key: &str) -> Result<Option<String>, CommandError> {
    Ok(conn.query_row(
        "SELECT coalesce(
             (SELECT value FROM system_settings WHERE key = 'studio.runProject:' || ?2),
             (SELECT json_extract(body, '$.queueProjectId') FROM sync_outbox
              WHERE kind = ?1 AND json_valid(body) AND json_extract(body, '$.runKey') = ?2 LIMIT 1)
         )",
        params![PRODUCTION_EVENT, run_key],
        |row| row.get(0),
    )?)
}

fn enqueue_return(
    conn: &Connection,
    run_key: &str,
    project_id: Option<&str>,
    paired: bool,
) -> Result<(), CommandError> {
    outbox::enqueue(
        conn,
        PRODUCTION_RETURN,
        &format!("run:{run_key}"),
        &json!({ "runKey": run_key, "queueProjectId": project_id, "returnProtected": paired }),
    )
    .map_err(storage)
}

fn should_return_unfinished(conn: &Connection, key: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT coalesce(
            (SELECT value = 'online' FROM system_settings WHERE key = 'studio.runMode:' || ?1),
            1
         ) OR EXISTS (SELECT 1 FROM sync_outbox
                     WHERE kind = ?2 AND json_extract(body, '$.runKey') = ?1)",
        params![key, PRODUCTION_EVENT],
        |row| row.get(0),
    )
}

/// At start, abort only incomplete runs that have no publication intent.
pub fn return_unfinished_runs(state: &AppState) {
    let keys: Vec<(String, bool)> = state
        .lock_db()
        .ok()
        .and_then(|conn| {
            let mut statement = conn
                .prepare(
                    "SELECT t.run_key,
                        NOT EXISTS (SELECT 1 FROM system_settings WHERE key = 'studio.runMode:' || t.run_key)
                        AND EXISTS (SELECT 1 FROM export_runs e WHERE e.wristband_id = t.wristband_id)
                     FROM sync_pending_takes t
                     WHERE NOT EXISTS (
                         SELECT 1 FROM system_settings WHERE key = 'studio.runPublication:' || t.run_key
                     )
                     ORDER BY t.started_at_ms",
                )
                .ok()?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .ok()?
                .collect::<Result<_, _>>()
                .ok()
        })
        .unwrap_or_default();
    for (key, uncertain) in keys {
        // An offline run whose report is still waiting never printed: the
        // report goes. Otherwise the sheets are given back.
        let dropped = state.lock_db().and_then(|conn| {
            let tx = conn.unchecked_transaction().map_err(storage)?;
            if uncertain {
                let project = return_project(&tx, &key)?;
                enqueue_return(&tx, &key, project.as_deref(), false)?;
                outbox::refused(&tx, tx.last_insert_rowid(), outbox::CONFIRM_LEGACY_RETURN)?;
            } else if should_return_unfinished(&tx, &key)? {
                drop_event_or_return(&tx, &key)?;
            }
            clear_pending_run(&tx, &key)?;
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
            enqueue_return(&tx, key, None, false)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_dataset::{CodeRegistry, Datasets, RegistryError};
    use kemxtri_project_file::db::{all_migrations, migrate};
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    struct FixtureRegistry<'a>(&'a Connection, &'a Link);

    impl CodeRegistry for FixtureRegistry<'_> {
        fn reserve_range(&self, _: &str, _: &str, _: &[String]) -> Result<(), RegistryError> {
            unreachable!("the import has no new ranges")
        }

        fn register(
            &self,
            _: &str,
            _: &str,
            _: &str,
            _: &[String],
        ) -> Result<Vec<String>, RegistryError> {
            unreachable!("the import keeps existing registrations")
        }

        fn retire(&self, id: &str, codes: Option<&[String]>) -> Result<(), RegistryError> {
            queue_retirement(self.0, id, codes, Some(self.1))
                .map_err(|error| RegistryError::Failed(error.to_string()))
        }
    }

    #[test]
    fn rollback_cleanup_preserves_the_latest_receipt_for_each_code() {
        let old = json!({
            "wristbandId":"band", "projectId":"project", "codes":["A","B"],
            "generationProof":"first-proof",
        });
        let new = json!({
            "wristbandId":"band", "projectId":"project", "codes":["A","C"],
            "generationProof":"second-proof",
        });
        let receipts = latest_registration_receipts(vec![old.clone(), new.clone()]);
        let mut filtered = old;
        filtered["keepCodes"] = json!(["A"]);
        assert_eq!(receipts, vec![filtered, new]);
    }

    #[test]
    fn restore_reconciliation_replaces_unattempted_delete_with_project_facts() {
        let mut live = Connection::open_in_memory().unwrap();
        let mut staged = Connection::open_in_memory().unwrap();
        migrate(&mut live, &all_migrations(), &SystemClock).unwrap();
        migrate(&mut staged, &all_migrations(), &SystemClock).unwrap();
        let project = Projects::new(&staged, &SystemClock)
            .create_project(kemxtri_projects::ProjectInput {
                name: "Fixture restored project".into(),
                description: String::new(),
            })
            .unwrap();
        queue_project_delete(&live, &project.id, BTreeMap::new(), None).unwrap();
        sync::put_back(&staged, sync::keep(&live).unwrap()).unwrap();
        let replacement = staged.unchecked_transaction().unwrap();
        replaced(
            &replacement,
            &local_ids(&live).unwrap(),
            &local_ids(&staged).unwrap(),
            None,
        )
        .unwrap();
        replacement.commit().unwrap();
        let remaining = outbox::pending(&staged).unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].kind, PROJECT_FACTS);
        assert_eq!(remaining[0].scope, project.id);
        assert_eq!(outbox::pending(&live).unwrap()[0].kind, DELETE_FACTS);
    }

    #[test]
    fn reservation_refresh_waits_for_facts_covering_the_latest_debit() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        let project = projects
            .create_project(kemxtri_projects::ProjectInput {
                name: "Fixture".into(),
                description: String::new(),
            })
            .unwrap();
        let band = projects
            .add_wristband(
                &project.id,
                kemxtri_projects::WristbandInput {
                    name: "Fixture sheet stock".into(),
                    description: String::new(),
                    category: "Fixture".into(),
                    material: "fixture".into(),
                    quantity: 10,
                    security_cut: kemxtri_projects::SecurityCutDto::Left,
                },
            )
            .unwrap()
            .id;
        let snapshot = |sheets| {
            [json!({"wristbandId":band,"material":"fixture","sheets":sheets,"tracked":true})]
        };
        let quota = || {
            conn.query_row(
                "SELECT sheets FROM sync_reserved WHERE wristband_id=?1",
                [&band],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
        };
        let mut staged = Connection::open_in_memory().unwrap();
        rusqlite::backup::Backup::new(&conn, &mut staged)
            .unwrap()
            .step(-1)
            .unwrap();
        let export = |first_row, last_row| {
            let run = Exports::new(&conn, &SystemClock)
                .record(kemxtri_export::RunInput {
                    wristband_id: band.clone(),
                    project_id: project.id.clone(),
                    scope: ScopeDto::All,
                    first_row,
                    last_row,
                    first_sheet: first_row,
                    last_sheet: last_row,
                })
                .unwrap();
            conn.execute(
                "UPDATE export_runs SET generated_at_ms = ?1 WHERE id = ?2",
                params![last_row, run.id],
            )
            .unwrap();
            Datasets::new(&conn, &SystemClock).lock(&band).unwrap();
            run
        };
        sync::apply_reserved_snapshot(&conn, &snapshot(10), 1).unwrap();
        for (run_key, sheets, first, last) in [("first", 4, 1, 4), ("second", 1, 5, 5)] {
            bind_reservation_export(
                &conn,
                run_key,
                &export(first, last),
                Some(&json!({"runKey":run_key,"sheets":sheets})),
            )
            .unwrap();
            finish_publication(&conn, run_key).unwrap();
        }
        let reports = outbox::pending(&conn).unwrap();
        finish_production_event(&conn, &reports[0]).unwrap();
        outbox::refused(&conn, reports[1].id, "fixture review").unwrap();
        sync_wristband(&conn, &band).unwrap();
        sync::apply_reserved_snapshot(&conn, &snapshot(10), 2).unwrap();
        assert_eq!(quota() - unreported_sheets(&conn, &band).unwrap(), 5);

        assert!(outbox::retry(&conn, reports[1].id).unwrap());
        let report = outbox::pending(&conn)
            .unwrap()
            .into_iter()
            .find(|item| item.kind == PRODUCTION_EVENT)
            .unwrap();
        finish_production_event(&conn, &report).unwrap();
        // Restore a snapshot from before either acknowledged production run.
        // Even if stale facts matched the restored local database, they could
        // not cover the exact exports persisted with the debits.
        assert!(guard_publications_restore(&conn, &staged).is_err());
        assert!(guard_reservation_unlock(&conn, &band).is_err());
        sync::put_back(&staged, sync::keep(&conn).unwrap()).unwrap();
        staged.execute("DELETE FROM sync_outbox", []).unwrap();
        let preprint_facts = wristband_facts(&staged, &band).unwrap();
        assert!(
            reservation_checkpoint(&staged, &band, &preprint_facts)
                .unwrap()
                .is_none()
        );
        sync::apply_reserved_snapshot(&staged, &snapshot(10), 3).unwrap();
        assert_eq!(
            staged
                .query_row(
                    "SELECT sheets FROM sync_reserved WHERE wristband_id=?1",
                    [&band],
                    |row| row.get::<_, i64>(0)
                )
                .unwrap(),
            5
        );
        let first_facts = outbox::pending(&conn)
            .unwrap()
            .into_iter()
            .find(|item| item.kind == WRISTBAND_FACTS)
            .unwrap();
        let stale = json!({"id":band,"printedLastRow":0});
        assert!(
            reservation_checkpoint(&conn, &band, &stale)
                .unwrap()
                .is_none()
        );
        let checkpoint = reservation_checkpoint(&conn, &band, &first_facts.body)
            .unwrap()
            .unwrap();
        let third = export(6, 7);
        let tx = conn.unchecked_transaction().unwrap();
        spend_reserved(&tx, &band, 2, "third", None).unwrap();
        bind_reservation_export(&tx, "third", &third, None).unwrap();
        tx.commit().unwrap();
        finish_wristband_facts(&conn, &first_facts, &checkpoint).unwrap();
        sync::apply_reserved_snapshot(&conn, &snapshot(10), 3).unwrap();
        assert_eq!(quota(), 3);

        // The guard is part of this PC's state even with no matching facts
        // waiting. A restore preserves it so sync can publish current facts.
        rusqlite::backup::Backup::new(&conn, &mut staged)
            .unwrap()
            .step(-1)
            .unwrap();
        assert!(guard_publications_restore(&conn, &staged).is_ok());
        sync::put_back(&staged, sync::keep(&conn).unwrap()).unwrap();
        assert_eq!(staged.query_row("SELECT value FROM system_settings WHERE key = 'studio.reservationFacts:' || ?1",
            [&band], |row| row.get::<_, String>(0)).unwrap(), conn.query_row("SELECT value FROM system_settings WHERE key = 'studio.reservationFacts:' || ?1",
            [&band], |row| row.get::<_, String>(0)).unwrap());
        sync::queue_unconfirmed_reservation_facts(&conn).unwrap();
        let latest_facts = outbox::pending(&conn)
            .unwrap()
            .into_iter()
            .find(|item| item.kind == WRISTBAND_FACTS)
            .unwrap();
        let latest_checkpoint = reservation_checkpoint(&conn, &band, &latest_facts.body)
            .unwrap()
            .unwrap();
        finish_wristband_facts(&conn, &latest_facts, &latest_checkpoint).unwrap();
        assert!(guard_reservation_unlock(&conn, &band).is_ok());
        sync::apply_reserved_snapshot(&conn, &snapshot(7), 4).unwrap();
        assert_eq!(quota(), 7);
    }

    #[test]
    fn legacy_debit_uses_queued_export_coverage_and_can_settle_a_return() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let legacy_root = uuid::Uuid::now_v7().to_string();
        let legacy_facts_root = uuid::Uuid::now_v7().to_string();
        let report = json!({"runKey":"old-run","sheets":4});
        let facts =
            json!({"exportRuns":[{"id":"old-export"}], "exportLocked":true, "printedLastRow":4});
        outbox::enqueue_with_key(&conn, &legacy_root, PRODUCTION_EVENT, "band", &report).unwrap();
        outbox::enqueue_with_key(&conn, &legacy_facts_root, WRISTBAND_FACTS, "band", &facts)
            .unwrap();
        let item = outbox::pending(&conn).unwrap().remove(0);
        finish_production_event(&conn, &item).unwrap();
        assert!(
            ReservationDebits::load(&conn, "band")
                .unwrap()
                .covers(&facts)
        );
        assert!(
            !ReservationDebits::load(&conn, "band")
                .unwrap()
                .covers(&json!({"exportRuns":[]}))
        );
        let tx = conn.unchecked_transaction().unwrap();
        spend_reserved(&tx, "band", 2, "cancelled-run", None).unwrap();
        assert!(!ReservationDebits::load(&tx, "band").unwrap().covers(&facts));
        settle_returned_debit(&tx, "cancelled-run").unwrap();
        assert!(ReservationDebits::load(&tx, "band").unwrap().covers(&facts));
        tx.commit().unwrap();
    }

    #[test]
    fn production_ack_and_offline_reservation_rollback_together() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        conn.execute("INSERT INTO sync_reserved (wristband_id,material,sheets,tracked,synced_at_ms) VALUES ('band','fixture',10,1,0)", []).unwrap();
        outbox::enqueue(
            &conn,
            PRODUCTION_EVENT,
            "band",
            &json!({"runKey":"stable-run","sheets":4}),
        )
        .unwrap();
        let queued = outbox::pending(&conn).unwrap().remove(0);
        let sheets = || {
            conn.query_row(
                "SELECT sheets FROM sync_reserved WHERE wristband_id='band'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
        };
        conn.execute_batch("CREATE TRIGGER fixture_interrupt_debit BEFORE UPDATE ON sync_reserved
                            BEGIN SELECT raise(ABORT, 'between outbox delete and reservation debit'); END;").unwrap();
        assert!(finish_production_event(&conn, &queued).is_err());
        assert_eq!(sheets(), 10);
        assert_eq!(
            outbox::pending(&conn).unwrap()[0].request_key(),
            queued.request_key()
        );
        conn.execute_batch("DROP TRIGGER fixture_interrupt_debit")
            .unwrap();
        finish_production_event(&conn, &queued).unwrap();
        finish_production_event(&conn, &queued).unwrap();
        outbox::enqueue(&conn, PRODUCTION_EVENT, "band", &queued.body).unwrap();
        let same_run = outbox::pending(&conn).unwrap().remove(0);
        finish_production_event(&conn, &same_run).unwrap();
        assert_eq!(sheets(), 6);
        assert!(outbox::pending(&conn).unwrap().is_empty());
    }

    #[test]
    fn production_return_records_the_project_without_changing_wire_arguments() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let report = json!({
            "wristbandId":"fixture-band",
            "runKey":"fixture-run",
            "queueProjectId":"fixture-project",
        });
        record_offline_run(&conn, "fixture-band", "fixture-run", &report).unwrap();
        drop_event_or_return(&conn, "fixture-run").unwrap();
        assert!(outbox::pending(&conn).unwrap().is_empty());
        record_offline_run(&conn, "fixture-band", "fixture-run", &report).unwrap();
        let pending = outbox::pending(&conn).unwrap().remove(0);
        outbox::mark_delivery(&conn, pending.id).unwrap();
        drop_event_or_return(&conn, "fixture-run").unwrap();
        let item = outbox::pending(&conn).unwrap().remove(0);
        assert_eq!(item.kind, PRODUCTION_RETURN);
        assert_eq!(item.scope, "run:fixture-run");
        let mut args = item.body;
        assert_eq!(args["queueProjectId"], "fixture-project");
        assert_eq!(args["returnProtected"], true);
        outbox::strip_local_fields(&mut args);
        assert_eq!(args, json!({"runKey":"fixture-run"}));
    }

    #[test]
    fn startup_parks_a_v7_report_without_attempts_until_its_return_settles() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let legacy = uuid::Uuid::now_v7().to_string();
        let report = json!({"runKey":"fixture-run","wristbandId":"fixture-band"});
        conn.execute(
            "INSERT INTO sync_outbox (key,kind,scope,body,created_at_ms)
             VALUES (?1,'productionEvent','fixture-band',?2,0)",
            params![legacy, report.to_string()],
        )
        .unwrap();
        record_pending_run(
            &conn,
            "fixture-band",
            "fixture-run",
            Some("fixture-project"),
        )
        .unwrap();
        let state = AppState {
            db: std::sync::Mutex::new(conn),
            data_dir: Default::default(),
            assets_dir: Default::default(),
            generation: Default::default(),
            keychain_id: "fixture".into(),
            default_server_url: "http://127.0.0.1:1",
        };
        return_unfinished_runs(&state);
        let conn = state.lock_db().unwrap();
        let queued = outbox::pending(&conn).unwrap();
        assert_eq!(queued.len(), 1);
        assert_eq!(queued[0].kind, PRODUCTION_RETURN);
        assert_eq!(queued[0].body["queueProjectId"], "fixture-project");
        let attempts: i64 = conn
            .query_row(
                "SELECT attempts FROM sync_outbox WHERE key = ?1",
                [&legacy],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(attempts, 0);
    }

    #[test]
    fn online_reimport_keeps_retained_codes_and_queues_proof_for_removed_codes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let conn = &mut Connection::open_in_memory().unwrap();
        migrate(conn, &all_migrations(), &SystemClock).unwrap();
        conn.execute_batch(
            "INSERT INTO dataset_issued_codes
                 (code,wristband_id,project_id,source,status,issued_at_ms) VALUES
                 ('KEEP','band','project','imported','active',20),
                 ('DROP','band','project','manual','active',21),
                 ('UID123','band','project','generated','active',22);",
        )
        .unwrap();
        let proof_request = std::thread::spawn(move || {
            let mut stream = listener.accept().unwrap().0;
            stream.set_read_timeout(Some(PING_TIMEOUT)).unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert!(line.starts_with("POST /api/v1/studio/retirement-proof "));
            let mut length = None;
            loop {
                line.clear();
                assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = Some(value.trim().parse::<usize>().unwrap());
                }
            }
            let mut body = vec![0; length.unwrap()];
            reader.read_exact(&mut body).unwrap();
            let reply = r#"{"generationProof":"fixture-proof"}"#;
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
            serde_json::from_slice::<Value>(&body).unwrap()
        });
        let link = Link {
            base_url,
            token: "fixture-session".into(),
            device_id: "fixture-device".into(),
            version_ok: AtomicBool::new(true),
        };
        let registry = FixtureRegistry(conn, &link);
        Datasets::with_registry(conn, &SystemClock, &registry)
            .import(
                "band",
                "project",
                "replacement.csv",
                &["QR".into()],
                vec![vec!["KEEP".into()], vec!["UID123".into()]],
            )
            .unwrap();
        let queue = outbox::pending(conn).unwrap();
        assert_eq!(queue.len(), 1);
        assert_eq!(
            queue[0].body,
            json!({"wristbandId":"band","projectId":"project","codes":["DROP","UID123"],"generationProof":"fixture-proof"})
        );
        assert_eq!(
            proof_request.join().unwrap(),
            json!({"wristbandId":"band","projectId":"project","codes":["DROP","UID123"]})
        );
        let active: String = conn.query_row(
            "SELECT code || ':' || issued_at_ms FROM dataset_issued_codes WHERE status='active'",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(active, "KEEP:20");
    }
}
