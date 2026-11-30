//! The outbox: what the server still has to hear, kept in `sync_outbox` of
//! Studio's own database, so a change made offline (or just before closing)
//! is sent at the next start instead of being lost.
//!
//! An item is written in the same transaction as the change it reports, and
//! sent in id order. Nothing here talks to the network, and nothing keeps
//! the database locked while an item is on its way.

use std::collections::BTreeSet;
use std::sync::Mutex;

use kemxtri_kernel::clock::{Clock, SystemClock};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

/// Facts about a project (created, renamed).
pub const PROJECT_FACTS: &str = "projectFacts";
/// Facts about a wristband (material, quantity, printed rows, runs).
pub const WRISTBAND_FACTS: &str = "wristbandFacts";
/// A wristband or a project was deleted.
pub const DELETE_FACTS: &str = "deleteFacts";
/// The sheets of a Generate run go back to stock.
pub const PRODUCTION_RETURN: &str = "productionReturn";
/// A run printed offline: the sheets it used leave stock.
pub const PRODUCTION_EVENT: &str = "productionEvent";
/// Codes of a wristband are retired in the registry.
pub const CODES_RETIRE: &str = "codesRetire";

/// One outbox row.
#[derive(Debug, Clone)]
pub struct Item {
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub scope: String,
    pub body: Value,
    pub created_at_ms: i64,
    pub attempts: i64,
    pub retries: i64,
    pub last_error: Option<String>,
}

impl Item {
    /// The idempotency key of the request: stable across retries after a
    /// timeout, new after the user presses Retry (a refusal is kept by the
    /// server under the old one).
    pub fn request_key(&self) -> String {
        format!("ob-{}-{}", self.key, self.retries)
    }
}

fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    let body: String = row.get(4)?;
    Ok(Item {
        id: row.get(0)?,
        key: row.get(1)?,
        kind: row.get(2)?,
        scope: row.get(3)?,
        body: serde_json::from_str(&body).unwrap_or(Value::Null),
        created_at_ms: row.get(5)?,
        attempts: row.get(6)?,
        retries: row.get(7)?,
        last_error: row.get(8)?,
    })
}

const COLUMNS: &str = "id, key, kind, scope, body, created_at_ms, attempts, retries, last_error";

/// Adds an item.
pub fn enqueue(conn: &Connection, kind: &str, scope: &str, body: &Value) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO sync_outbox (key, kind, scope, body, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            uuid::Uuid::now_v7().to_string(),
            kind,
            scope,
            body.to_string(),
            SystemClock.now_unix_ms()
        ],
    )?;
    Ok(())
}

/// Adds an item unless the newest pending item of the same kind and scope
/// already says the same (starting the app sends every fact again).
pub fn enqueue_unless_same(
    conn: &Connection,
    kind: &str,
    scope: &str,
    body: &Value,
) -> rusqlite::Result<()> {
    let latest: Option<String> = conn
        .query_row(
            "SELECT body FROM sync_outbox WHERE kind = ?1 AND scope = ?2 AND state = 'pending'
             ORDER BY id DESC LIMIT 1",
            params![kind, scope],
            |row| row.get(0),
        )
        .optional()?;
    if latest.is_some_and(|latest| {
        serde_json::from_str::<Value>(&latest).is_ok_and(|latest| &latest == body)
    }) {
        return Ok(());
    }
    enqueue(conn, kind, scope, body)
}

/// Drops the pending items of `kind` about `scope` (what a delete makes moot).
pub fn cancel(conn: &Connection, kind: &str, scope: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM sync_outbox WHERE kind = ?1 AND scope = ?2 AND state = 'pending'",
        params![kind, scope],
    )?;
    Ok(())
}

/// Items waiting to be sent, oldest first.
pub fn pending(conn: &Connection) -> rusqlite::Result<Vec<Item>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM sync_outbox WHERE state = 'pending' ORDER BY id"
    ))?;
    statement.query_map([], read)?.collect()
}

/// A code that was re-entered before the queue reached the server is active
/// again. Drop it from this retirement without blocking other outbox items.
pub fn retirement_body(conn: &Connection, item: &Item) -> rusqlite::Result<Value> {
    let Some(codes) = item.body["codes"].as_array() else {
        return Ok(item.body.clone());
    };
    let mut statement = conn.prepare(
        "SELECT NOT EXISTS (
            SELECT 1 FROM dataset_issued_codes
            WHERE wristband_id = ?1 AND code = ?2 AND status = 'active'
        )",
    )?;
    let mut retired = Vec::new();
    for code in codes.iter().filter_map(Value::as_str) {
        if statement.query_row(params![item.scope, code], |row| row.get(0))? {
            retired.push(code);
        }
    }
    Ok(serde_json::json!({ "wristbandId": item.scope, "codes": retired }))
}

/// Items the server refused for good, oldest first.
pub fn failed(conn: &Connection) -> rusqlite::Result<Vec<Item>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM sync_outbox WHERE state = 'failed' ORDER BY id"
    ))?;
    statement.query_map([], read)?.collect()
}

/// The scopes with a failed item: later items about them wait.
pub fn blocked_scopes(conn: &Connection) -> rusqlite::Result<BTreeSet<String>> {
    let mut statement =
        conn.prepare("SELECT DISTINCT scope FROM sync_outbox WHERE state = 'failed'")?;
    statement.query_map([], |row| row.get(0))?.collect()
}

/// How many items wait, and how many failed.
pub fn counts(conn: &Connection) -> rusqlite::Result<(u32, u32)> {
    conn.query_row(
        "SELECT COALESCE(SUM(state = 'pending'), 0), COALESCE(SUM(state = 'failed'), 0)
         FROM sync_outbox",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// The item on its way to the server right now (one at a time). Set and
/// read while holding the database lock.
static IN_FLIGHT: Mutex<Option<i64>> = Mutex::new(None);

/// The item being sent, if any: it may reach the server even if its row is
/// deleted meanwhile.
pub fn in_flight() -> Option<i64> {
    *IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Marks the item as on its way, if it still waits (a delete or a cancel may
/// have dropped it since the pass listed it). It counts as on its way until
/// the returned guard is dropped.
pub fn claim(conn: &Connection, id: i64) -> rusqlite::Result<Option<InFlight>> {
    let waiting = conn
        .query_row(
            "SELECT 1 FROM sync_outbox WHERE id = ?1 AND state = 'pending'",
            [id],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !waiting {
        return Ok(None);
    }
    *IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    Ok(Some(InFlight))
}

/// See [`claim`].
pub struct InFlight;

impl Drop for InFlight {
    fn drop(&mut self) {
        *IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// The item went through.
pub fn sent(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM sync_outbox WHERE id = ?1", [id])?;
    Ok(())
}

/// A try failed for a reason that may pass (no connection, busy server).
pub fn attempted(conn: &Connection, id: i64, error: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sync_outbox SET attempts = attempts + 1, last_error = ?2 WHERE id = ?1",
        params![id, error],
    )?;
    Ok(())
}

/// The server refused the item itself: it stays, failed, until the user
/// retries or discards it.
pub fn refused(conn: &Connection, id: i64, error: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sync_outbox SET state = 'failed', attempts = attempts + 1, last_error = ?2
         WHERE id = ?1",
        params![id, error],
    )?;
    Ok(())
}

/// Puts a failed item back in line (under a new request key).
pub fn retry(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    Ok(conn.execute(
        "UPDATE sync_outbox SET state = 'pending', attempts = 0, retries = retries + 1,
            last_error = NULL WHERE id = ?1 AND state = 'failed'",
        [id],
    )? > 0)
}

/// Removes a failed item; returns it, so the caller can send what it was
/// about afresh.
pub fn discard(conn: &Connection, id: i64) -> rusqlite::Result<Option<Item>> {
    let item = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM sync_outbox WHERE id = ?1 AND state = 'failed'"),
            [id],
            read,
        )
        .optional()?;
    if item.is_some() {
        conn.execute("DELETE FROM sync_outbox WHERE id = ?1", [id])?;
    }
    Ok(item)
}
