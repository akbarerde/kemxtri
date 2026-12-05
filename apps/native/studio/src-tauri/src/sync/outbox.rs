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
/// A registration whose response was lost before a local rollback.
pub const REGISTRATION_RECOVERY: &str = "registrationRecovery";
pub(crate) const CONFIRM_LEGACY_RETURN: &str = "error.studio.confirmLegacyReturn";

pub(crate) fn strip_local_fields(body: &mut Value) {
    if let Some(fields) = body.as_object_mut() {
        for key in [
            "queueProjectId",
            "queueOrder",
            "registrationOrigin",
            "deliveryStarted",
            "returnProtected",
            "queueReservationExport",
        ] {
            fields.remove(key);
        }
    }
}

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

    pub fn legacy(&self) -> bool {
        !uuid::Uuid::parse_str(&self.key).is_ok_and(|key| key.get_version_num() == 4)
    }

    pub(super) fn registration_cleanup(&self) -> bool {
        self.kind == REGISTRATION_RECOVERY || self.body.get("registrationOrigin").is_some()
    }
}

pub(crate) fn request_namespace(key: Option<&str>) -> &'static str {
    let fresh = key
        .and_then(|key| key.strip_prefix("ob-")?.rsplit_once('-'))
        .and_then(|(root, _)| uuid::Uuid::parse_str(root).ok())
        .is_some_and(|root| root.get_version_num() == 4);
    if fresh { "studio/outbox" } else { "rpc" }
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
    enqueue_with_key(conn, &uuid::Uuid::new_v4().to_string(), kind, scope, body)
}

pub(crate) fn enqueue_with_key(
    conn: &Connection,
    key: &str,
    kind: &str,
    scope: &str,
    body: &Value,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO sync_outbox (key, kind, scope, body, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (key) DO NOTHING",
        params![
            key,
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
        serde_json::from_str::<Value>(&latest).is_ok_and(|mut latest| {
            if let Some(fields) = latest.as_object_mut() {
                fields.remove("deliveryStarted");
            }
            &latest == body
        })
    }) {
        return Ok(());
    }
    enqueue(conn, kind, scope, body)
}

/// Drops the pending items of `kind` about `scope` (what a delete makes moot).
pub fn cancel(conn: &Connection, kind: &str, scope: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM sync_outbox WHERE kind = ?1 AND scope = ?2 AND state = 'pending'
           AND (kind <> 'wristbandFacts' OR
                (substr(key, 15, 1) = '4' AND json_extract(body, '$.deliveryStarted') IS NOT 1))",
        params![kind, scope],
    )?;
    Ok(())
}

/// Replacing local data supersedes deletes of that same data only when no
/// request in the affected cascade can still commit at Core.
pub(crate) fn cancel_replaced_deletes(
    conn: &Connection,
    projects: &BTreeSet<&str>,
    bands: &BTreeSet<&str>,
) -> rusqlite::Result<bool> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM sync_outbox WHERE kind IN (?1, ?2) ORDER BY id"
    ))?;
    let items = statement
        .query_map(params![DELETE_FACTS, CODES_RETIRE], read)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let restored_band = |item: &Item| bands.contains(item.scope.as_str());
    let mut roots = BTreeSet::new();
    for item in items.iter().filter(|item| item.kind == DELETE_FACTS) {
        let dependencies = item.body["deleteDependencies"].as_object();
        let restored_project = item.body["projectId"]
            .as_str()
            .is_some_and(|id| projects.contains(id));
        if restored_band(item)
            || restored_project
            || dependencies
                .is_some_and(|children| children.keys().any(|id| bands.contains(id.as_str())))
        {
            roots.insert(item.key.as_str());
            if let Some(children) = dependencies {
                roots.extend(
                    children
                        .iter()
                        .filter(|(band, _)| bands.contains(band.as_str()))
                        .filter_map(|(_, root)| root.as_str()),
                );
            }
        }
    }
    let obsolete: Vec<_> = items
        .iter()
        .filter(|item| {
            roots.contains(item.key.as_str())
                || (item.kind == CODES_RETIRE
                    && (item.body["deleteRoot"]
                        .as_str()
                        .is_some_and(|root| roots.contains(root))
                        || (item.body["codes"].is_null() && restored_band(item))))
        })
        .collect();
    let in_flight = in_flight();
    if obsolete.iter().any(|item| {
        item.legacy()
            || item.attempts != 0
            || item.retries != 0
            || item.last_error.is_some()
            || Some(item.id) == in_flight
            || item.body["deliveryStarted"] == 1
            || item.body["retirementPrepared"] == true
    }) {
        return Ok(false);
    }
    for item in obsolete {
        conn.execute("DELETE FROM sync_outbox WHERE id = ?1", [item.id])?;
    }
    Ok(true)
}

/// Items waiting to be sent, oldest first.
pub fn pending(conn: &Connection) -> rusqlite::Result<Vec<Item>> {
    let mut statement = conn.prepare(&format!(
        "WITH sendable AS (
            SELECT *, CASE WHEN json_valid(body) THEN body ELSE '{{}}' END AS fields
            FROM sync_outbox WHERE state = 'pending'
         )
         SELECT {COLUMNS} FROM sendable WHERE json_extract(fields, '$.returnPending') IS NOT 1
         ORDER BY CASE WHEN kind = 'registrationRecovery'
                           OR json_type(fields, '$.registrationOrigin') = 'object' THEN 0 ELSE 1 END,
                  coalesce(json_extract(fields, '$.queueOrder'), id), id"
    ))?;
    statement.query_map([], read)?.collect()
}

/// Before the first send, preserve the signed list and exclude codes that
/// are locally active again. Persist that choice before the request can
/// reach Core. After a possible delivery, a newly reactivated code only
/// permits replay or review, with the same signed targets and fingerprint.
pub fn retirement_body(conn: &Connection, item: &Item) -> rusqlite::Result<Option<Value>> {
    let mut body = item.body.clone();
    let prepared = body
        .as_object_mut()
        .is_some_and(|object| object.remove("retirementPrepared").is_some());
    let fresh = !item.legacy();
    let first = fresh && !prepared && item.attempts == 0 && item.retries == 0;
    let Some(codes) = item.body["codes"].as_array() else {
        let has_active: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM dataset_issued_codes WHERE wristband_id = ?1 AND status = 'active')",
            [&item.scope],
            |row| row.get(0),
        )?;
        if has_active && first {
            // The wristband returned locally before the first send. Its
            // previous delete no longer authorizes an automatic bulk retire.
            sent(conn, item.id)?;
            return Ok(None);
        }
        if !prepared {
            remember_retirement(conn, item.id, &body)?;
        }
        if has_active {
            body["reviewOnly"] = Value::Bool(true);
        }
        return Ok(Some(body));
    };
    let mut statement = conn.prepare_cached(
        "SELECT EXISTS (
            SELECT 1 FROM dataset_issued_codes
            WHERE wristband_id = ?1 AND code = ?2 AND status = 'active'
        )",
    )?;
    let keep = item.body["keepCodes"].as_array();
    let mut active = Vec::new();
    let mut retired = Vec::new();
    for code in codes.iter().filter_map(Value::as_str) {
        if keep.is_some_and(|keep| keep.iter().any(|value| value.as_str() == Some(code)))
            || statement.query_row(params![item.scope, code], |row| row.get(0))?
        {
            active.push(code);
        } else {
            retired.push(code);
        }
    }
    if !fresh {
        if !prepared {
            remember_retirement(conn, item.id, &body)?;
        }
        if !active.is_empty() {
            body["reviewOnly"] = Value::Bool(true);
            return Ok(Some(body));
        }
        return Ok(Some(
            serde_json::json!({ "wristbandId": item.scope, "codes": retired }),
        ));
    }
    if first {
        if retired.is_empty() && !active.is_empty() {
            sent(conn, item.id)?;
            return Ok(None);
        }
        if !active.is_empty() {
            body["keepCodes"] = serde_json::json!(active);
        }
        remember_retirement(conn, item.id, &body)?;
    } else if active.iter().any(|code| {
        !body["keepCodes"]
            .as_array()
            .is_some_and(|keep| keep.iter().any(|value| value.as_str() == Some(code)))
    }) {
        body["reviewOnly"] = Value::Bool(true);
    }
    if !prepared && !first {
        remember_retirement(conn, item.id, &item.body)?;
    }
    Ok(Some(body))
}

fn remember_retirement(conn: &Connection, id: i64, body: &Value) -> rusqlite::Result<()> {
    let mut saved = body.clone();
    saved["retirementPrepared"] = Value::Bool(true);
    conn.execute(
        "UPDATE sync_outbox SET body = ?2 WHERE id = ?1 AND state = 'pending'",
        params![id, saved.to_string()],
    )?;
    Ok(())
}

/// Items the server refused for good, oldest first.
pub fn failed(conn: &Connection) -> rusqlite::Result<Vec<Item>> {
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM sync_outbox WHERE state = 'failed' ORDER BY id"
    ))?;
    statement.query_map([], read)?.collect()
}

/// The scopes with a failed item: later items about them wait.
pub fn blocked_scopes(conn: &Connection) -> rusqlite::Result<(BTreeSet<String>, BTreeSet<String>)> {
    let mut regular = BTreeSet::new();
    let mut recovery = BTreeSet::new();
    for item in failed(conn)? {
        if item.body["returnPending"] == 1 {
            continue;
        }
        if item.registration_cleanup() {
            recovery.insert(item.scope.clone());
        }
        regular.insert(item.scope);
    }
    Ok((regular, recovery))
}

pub(super) fn project_queue(
    conn: &Connection,
    project: &str,
) -> rusqlite::Result<(BTreeSet<String>, bool)> {
    let mut statement = conn.prepare(
        "WITH scoped AS (
            SELECT o.scope, o.kind, coalesce(
                json_extract(o.body, '$.queueProjectId'),
                json_extract(o.body, '$.projectId'),
                CASE WHEN substr(o.key, 15, 1) <> '4'
                           AND o.kind IN ('deleteFacts', 'codesRetire') THEN NULL ELSE coalesce(
                (SELECT id FROM projects_projects WHERE id = o.scope),
                (SELECT project_id FROM projects_wristbands WHERE id = o.scope),
                (SELECT project_id FROM projects_wristbands WHERE id = json_extract(o.body, '$.wristbandId')),
                (SELECT CASE WHEN count(DISTINCT project_id) = 1 THEN min(project_id) END
                 FROM dataset_issued_codes WHERE wristband_id = o.scope)
                ) END
            ) AS project
            FROM sync_outbox o WHERE json_valid(o.body)
            UNION ALL
            SELECT 'run:' || t.run_key, 'productionReturn',
                (SELECT value FROM system_settings WHERE key = 'studio.runProject:' || t.run_key)
            FROM sync_pending_takes t
         )
         SELECT DISTINCT scope FROM scoped
         WHERE scope = ?1 OR project = ?1
             OR (project IS NULL AND kind IN ('deleteFacts', 'codesRetire', 'productionReturn', 'productionEvent'))",
    )?;
    let mut scopes = BTreeSet::new();
    let mut rows = statement.query([project])?;
    while let Some(row) = rows.next()? {
        scopes.insert(row.get(0)?);
    }
    let has_work = !scopes.is_empty();
    Ok((scopes, has_work))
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

pub(crate) fn mark_delivery(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE sync_outbox SET body = json_set(body, '$.deliveryStarted', 1) WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

pub(crate) fn unsettled_wristband_facts(
    conn: &Connection,
    wristband: &str,
) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM sync_outbox WHERE kind = ?1 AND scope = ?2
            AND (substr(key, 15, 1) <> '4' OR json_extract(body, '$.deliveryStarted') = 1)
         )",
        params![WRISTBAND_FACTS, wristband],
        |row| row.get(0),
    )
}

pub(super) fn registration_cleanup_pending(
    conn: &Connection,
    wristband: &str,
) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM sync_outbox WHERE scope = ?1 AND
              (kind = ?2 OR json_type(body, '$.registrationOrigin') = 'object')
         )",
        params![wristband, REGISTRATION_RECOVERY],
        |row| row.get(0),
    )
}

pub(crate) fn protected_failed_kind(
    conn: &Connection,
    id: i64,
) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT r.kind FROM sync_outbox r WHERE r.id = ?1 AND r.state = 'failed' AND (
              r.kind = ?3
              OR (r.kind = ?2 AND (json_extract(r.body, '$.returnProtected') = 1 OR EXISTS (
                  SELECT 1 FROM sync_outbox p WHERE p.kind = ?3
                    AND json_extract(p.body, '$.runKey') = json_extract(r.body, '$.runKey')
                    AND json_extract(p.body, '$.returnPending') = 1
              )))
            )",
        params![id, PRODUCTION_RETURN, PRODUCTION_EVENT],
        |row| row.get(0),
    )
    .optional()
}

pub(super) fn finish_production_return(
    conn: &Connection,
    id: i64,
    run: &str,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM sync_outbox WHERE kind = ?1
         AND json_extract(body, '$.returnPending') = 1 AND json_extract(body, '$.runKey') = ?2",
        params![PRODUCTION_EVENT, run],
    )?;
    sent(&tx, id)?;
    crate::server_link::settle_returned_debit(&tx, run)?;
    tx.commit()
}

pub fn finish_registration_recovery(
    conn: &Connection,
    item: &Item,
    receipts: &Value,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    if let Some(receipts) = receipts.as_array() {
        for mut receipt in receipts.iter().cloned() {
            receipt["queueOrder"] = serde_json::json!(item.id);
            receipt["registrationOrigin"] = item.body["origin"].clone();
            enqueue(&tx, CODES_RETIRE, &item.scope, &receipt)?;
        }
    }
    sent(&tx, item.id)?;
    tx.commit()
}

/// The item on its way to the server right now (one at a time). Set and
/// read while holding the database lock.
static IN_FLIGHT: Mutex<Option<i64>> = Mutex::new(None);

/// The item being sent, if any: it may reach the server even if its row is
/// deleted meanwhile.
pub fn in_flight() -> Option<i64> {
    *IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn retirement_in_flight(
    conn: &Connection,
    wristband: &str,
    reactivated: &[&str],
) -> rusqlite::Result<bool> {
    if reactivated.is_empty() {
        return Ok(false);
    }
    let current = in_flight();
    let mut statement = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM sync_outbox WHERE kind = ?1 AND scope = ?2"
    ))?;
    for item in statement.query_map(params![CODES_RETIRE, wristband], read)? {
        let item = item?;
        if !item.legacy()
            && current != Some(item.id)
            && item.body["retirementPrepared"] != true
            && item.attempts == 0
        {
            continue;
        }
        if item.body["codes"].as_array().is_none_or(|codes| {
            reactivated.iter().any(|code| {
                codes.iter().any(|value| value.as_str() == Some(code))
                    && !item.body["keepCodes"]
                        .as_array()
                        .is_some_and(|keep| keep.iter().any(|value| value.as_str() == Some(code)))
            })
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Marks the item as on its way, if it still waits (a delete or a cancel may
/// have dropped it since the pass listed it). It counts as on its way until
/// the returned guard is dropped.
pub fn claim(conn: &Connection, item: &Item) -> rusqlite::Result<Option<InFlight>> {
    let waiting = conn
        .query_row(
            "SELECT 1 FROM sync_outbox item WHERE id = ?1 AND key = ?2 AND retries = ?3 AND state = 'pending'
              AND json_extract(CASE WHEN json_valid(body) THEN body ELSE '{}' END, '$.returnPending') IS NOT 1
              AND (kind <> 'productionEvent' OR NOT EXISTS (
                   SELECT 1 FROM system_settings s
                   WHERE s.key = 'studio.runPublication:' || json_extract(item.body, '$.runKey')
              ))
              AND (kind <> 'wristbandFacts' OR (
                   NOT EXISTS (SELECT 1 FROM sync_pending_takes t JOIN system_settings s
                               ON s.key = 'studio.runPublication:' || t.run_key
                               WHERE t.wristband_id = item.scope)
               AND NOT EXISTS (SELECT 1 FROM sync_outbox event
                               WHERE event.kind = 'productionEvent' AND event.scope = item.scope)
              ))
              AND NOT EXISTS (
                  SELECT 1 FROM json_each(item.body, '$.deleteDependencies') dep JOIN sync_outbox child
                    ON child.key = dep.value OR (child.kind = 'codesRetire'
                       AND json_extract(child.body, '$.deleteRoot') = dep.value)
              )",
            params![item.id, item.key, item.retries],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !waiting {
        return Ok(None);
    }
    *IN_FLIGHT.lock().unwrap_or_else(|e| e.into_inner()) = Some(item.id);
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
    let tx = conn.unchecked_transaction()?;
    // An operator confirming an ambiguous legacy return must also prevent
    // the original report from being sent after the confirmed cancellation.
    tx.execute(
        "UPDATE sync_outbox SET body = json_set(body, '$.returnPending', 1)
         WHERE kind = ?1 AND json_extract(body, '$.runKey') = (
             SELECT json_extract(body, '$.runKey') FROM sync_outbox
             WHERE id = ?2 AND kind = ?3 AND state = 'failed' AND last_error = ?4
         )",
        params![
            PRODUCTION_EVENT,
            id,
            PRODUCTION_RETURN,
            CONFIRM_LEGACY_RETURN
        ],
    )?;
    let retried = tx.execute(
        "UPDATE sync_outbox SET state = 'pending', attempts = 0, retries = retries + 1,
            body = CASE WHEN kind = 'productionReturn' AND last_error = ?2
                        THEN json_set(body, '$.returnProtected', 1) ELSE body END,
            last_error = NULL WHERE id = ?1 AND state = 'failed'",
        params![id, CONFIRM_LEGACY_RETURN],
    )? > 0;
    tx.commit()?;
    Ok(retried)
}

/// Removes a failed item; returns it, so the caller can send what it was
/// about afresh.
pub fn discard(conn: &Connection, id: i64) -> rusqlite::Result<Option<Item>> {
    if protected_failed_kind(conn, id)?.is_some() {
        return Ok(None);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_project_file::db::{all_migrations, migrate};

    #[test]
    fn legacy_and_new_roots_stay_stable_when_retry_changes_the_suffix() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let legacy = "019426b3-7b00-7000-8000-000000000003";
        conn.execute(
            "INSERT INTO sync_outbox (key,kind,scope,body,created_at_ms) VALUES (?1, ?2, 'old-band', '{}', 1)",
            params![legacy, DELETE_FACTS],
        )
        .unwrap();
        enqueue(&conn, WRISTBAND_FACTS, "new-band", &serde_json::json!({})).unwrap();
        let items = pending(&conn).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].key, legacy);
        assert_eq!(request_namespace(Some(&items[0].request_key())), "rpc");
        let new = uuid::Uuid::parse_str(&items[1].key).unwrap();
        assert_eq!(new.get_version_num(), 4);
        assert_eq!(
            request_namespace(Some(&items[1].request_key())),
            "studio/outbox"
        );
        for item in &items {
            assert_eq!(item.request_key(), format!("ob-{}-0", item.key));
            refused(&conn, item.id, "fixture").unwrap();
            assert!(retry(&conn, item.id).unwrap());
        }
        let retried = pending(&conn).unwrap();
        for (initial, current) in items.iter().zip(retried) {
            assert_eq!(initial.key, current.key);
            assert_eq!(current.request_key(), format!("ob-{}-1", initial.key));
            assert_eq!(
                request_namespace(Some(&initial.request_key())),
                request_namespace(Some(&current.request_key()))
            );
        }
    }

    #[test]
    fn fresh_retirement_keeps_the_payload_and_proof_captured_at_enqueue() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        conn.execute_batch(
            "CREATE TEMP TABLE dataset_issued_codes (wristband_id TEXT, code TEXT, status TEXT);
             INSERT INTO dataset_issued_codes VALUES ('band', 'B', 'active');",
        )
        .unwrap();
        let intent = serde_json::json!({"wristbandId": "band", "codes": ["A", "B"], "generationProof": "fixture-proof"});
        enqueue(&conn, CODES_RETIRE, "band", &intent).unwrap();
        let row = pending(&conn).unwrap().remove(0);
        let mut expected = intent.clone();
        expected["keepCodes"] = serde_json::json!(["B"]);
        assert_eq!(
            retirement_body(&conn, &row).unwrap(),
            Some(expected.clone())
        );
        let sending = claim(&conn, &row).unwrap().unwrap();
        assert!(retirement_in_flight(&conn, "band", &["A"]).unwrap());
        assert!(!retirement_in_flight(&conn, "band", &["B"]).unwrap());
        drop(sending);
        attempted(&conn, row.id, "response lost").unwrap();
        assert!(retirement_in_flight(&conn, "band", &["A"]).unwrap());
        assert!(!retirement_in_flight(&conn, "band", &["B"]).unwrap());
        conn.execute_batch(
            "DELETE FROM dataset_issued_codes;
             INSERT INTO dataset_issued_codes VALUES ('band', 'A', 'active');",
        )
        .unwrap();
        refused(&conn, row.id, "fixture").unwrap();
        assert!(retry(&conn, row.id).unwrap());
        let retried = pending(&conn).unwrap().remove(0);
        expected["reviewOnly"] = Value::Bool(true);
        assert_eq!(retirement_body(&conn, &retried).unwrap(), Some(expected));

        enqueue(
            &conn,
            CODES_RETIRE,
            "band",
            &serde_json::json!({
                "wristbandId":"band", "codes": ["A"], "generationProof": "fixture-proof"
            }),
        )
        .unwrap();
        let unsent = pending(&conn).unwrap().pop().unwrap();
        assert!(retirement_body(&conn, &unsent).unwrap().is_none());
        assert_eq!(pending(&conn).unwrap().len(), 1);
        sent(&conn, row.id).unwrap();
        assert!(!retirement_in_flight(&conn, "band", &["A"]).unwrap());
    }

    #[test]
    fn offline_retirement_has_no_delivery_time_proof() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let intent = serde_json::json!({"wristbandId": "band", "codes": ["A"]});
        enqueue(&conn, CODES_RETIRE, "band", &intent).unwrap();
        let row = pending(&conn).unwrap().remove(0);
        assert_eq!(retirement_body(&conn, &row).unwrap(), Some(intent.clone()));
        refused(&conn, row.id, "fixture").unwrap();
        assert!(retry(&conn, row.id).unwrap());
        let retried = pending(&conn).unwrap().remove(0);
        assert_eq!(retirement_body(&conn, &retried).unwrap(), Some(intent));
    }

    #[test]
    fn project_release_counts_pending_and_failed_work_including_deleted_wristbands() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        conn.execute_batch(
            "INSERT INTO dataset_issued_codes
                 (code,wristband_id,project_id,source,status,issued_at_ms) VALUES
                 ('LEGACY','deleted','project','imported','retired',20);",
        )
        .unwrap();
        enqueue(
            &conn,
            CODES_RETIRE,
            "deleted",
            &serde_json::json!({"wristbandId":"deleted","codes":null}),
        )
        .unwrap();
        enqueue(
            &conn,
            CODES_RETIRE,
            "aborted",
            &serde_json::json!({"wristbandId":"aborted","projectId":"project","codes":["C"]}),
        )
        .unwrap();
        enqueue(
            &conn,
            CODES_RETIRE,
            "outside",
            &serde_json::json!({"wristbandId":"outside","projectId":"other","codes":["D"]}),
        )
        .unwrap();
        let items = pending(&conn).unwrap();
        refused(&conn, items[1].id, "fixture").unwrap();
        assert_eq!(
            project_queue(&conn, "project").unwrap(),
            (BTreeSet::from(["aborted".into(), "deleted".into()]), true)
        );
        sent(&conn, items[0].id).unwrap();
        assert!(project_queue(&conn, "project").unwrap().1);
        discard(&conn, items[1].id).unwrap();
        assert!(!project_queue(&conn, "project").unwrap().1);
        assert!(project_queue(&conn, "other").unwrap().1);
        enqueue(
            &conn,
            DELETE_FACTS,
            "deleted-without-codes",
            &serde_json::json!({"wristbandId":"deleted-without-codes","queueProjectId":"project"}),
        )
        .unwrap();
        enqueue(
            &conn,
            PROJECT_FACTS,
            "project",
            &serde_json::json!({"id":"project"}),
        )
        .unwrap();
        enqueue(
            &conn,
            PRODUCTION_EVENT,
            "production-band",
            &serde_json::json!({"projectId":"project"}),
        )
        .unwrap();
        assert_eq!(
            project_queue(&conn, "project").unwrap(),
            (
                BTreeSet::from([
                    "deleted-without-codes".into(),
                    "production-band".into(),
                    "project".into()
                ]),
                true
            )
        );
        enqueue(
            &conn,
            PRODUCTION_RETURN,
            "run:run-fixture",
            &serde_json::json!({"runKey":"run-fixture","queueProjectId":"project"}),
        )
        .unwrap();
        assert_eq!(
            project_queue(&conn, "other").unwrap().0,
            BTreeSet::from(["outside".into()])
        );
        for (kind, scope, body) in [
            (
                DELETE_FACTS,
                "lost-delete",
                serde_json::json!({"wristbandId":"lost-delete"}),
            ),
            (
                CODES_RETIRE,
                "lost-retire",
                serde_json::json!({"wristbandId":"lost-retire","codes":null}),
            ),
            (
                PRODUCTION_RETURN,
                "run:lost-run",
                serde_json::json!({"runKey":"lost-run"}),
            ),
        ] {
            enqueue_with_key(&conn, &uuid::Uuid::now_v7().to_string(), kind, scope, &body).unwrap();
            for project in ["other", "project"] {
                assert!(project_queue(&conn, project).unwrap().0.contains(scope));
            }
        }
        assert!(
            project_queue(&conn, "project")
                .unwrap()
                .0
                .contains("run:run-fixture")
        );
    }

    #[test]
    fn recovered_registration_replaces_its_queue_position() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let attempt = serde_json::json!({"key":"fixture-key","queueProjectId":"project"});
        enqueue(&conn, REGISTRATION_RECOVERY, "band", &attempt).unwrap();
        enqueue(
            &conn,
            DELETE_FACTS,
            "band",
            &serde_json::json!({"wristbandId":"band"}),
        )
        .unwrap();
        let new = serde_json::json!({
            "wristbandId":"band","projectId":"project","codes":["A","C"],"generationProof":"new-proof",
        });
        let recovery = pending(&conn).unwrap().remove(0);
        finish_registration_recovery(&conn, &recovery, &serde_json::json!([new])).unwrap();
        let cleanups = pending(&conn).unwrap();
        assert_eq!(cleanups.len(), 2);
        assert_eq!(cleanups[0].body["generationProof"], "new-proof");
        assert_eq!(cleanups[1].kind, DELETE_FACTS);
    }

    #[test]
    fn bulk_retirement_is_cancelled_before_first_send_when_restore_reactivates_codes() {
        let mut live = Connection::open_in_memory().unwrap();
        let mut restored = Connection::open_in_memory().unwrap();
        migrate(&mut live, &all_migrations(), &SystemClock).unwrap();
        migrate(&mut restored, &all_migrations(), &SystemClock).unwrap();
        restored
            .execute_batch(
                "INSERT INTO dataset_issued_codes
                 (code,wristband_id,project_id,source,status,issued_at_ms) VALUES
                 ('A','band','project','manual','active',20);",
            )
            .unwrap();
        let payload = serde_json::json!({"wristbandId":"band","codes":null});
        enqueue(&live, CODES_RETIRE, "band", &payload).unwrap();
        crate::workflows::codes::guard_restored_codes(&live, &restored).unwrap();
        let item = pending(&live).unwrap().remove(0);
        retirement_body(&live, &item).unwrap();
        attempted(&live, item.id, "response lost").unwrap();
        assert!(crate::workflows::codes::guard_restored_codes(&live, &restored).is_err());
        sent(&live, item.id).unwrap();
        crate::workflows::codes::guard_restored_codes(&live, &restored).unwrap();
        enqueue(&restored, CODES_RETIRE, "band", &payload).unwrap();
        let unsent = pending(&restored).unwrap().remove(0);
        assert!(retirement_body(&restored, &unsent).unwrap().is_none());
        assert!(pending(&restored).unwrap().is_empty());

        let legacy = uuid::Uuid::now_v7().to_string();
        enqueue_with_key(&live, &legacy, CODES_RETIRE, "band", &payload).unwrap();
        assert!(crate::workflows::codes::guard_restored_codes(&live, &restored).is_err());
        enqueue_with_key(&restored, &legacy, CODES_RETIRE, "band", &payload).unwrap();
        let original = pending(&restored).unwrap().remove(0);
        assert_eq!(original.attempts, 0);
        assert_eq!(original.key, legacy);
        assert_eq!(
            retirement_body(&restored, &original).unwrap(),
            Some(serde_json::json!({"wristbandId":"band","codes":null,"reviewOnly":true})),
        );
        assert_eq!(pending(&restored).unwrap().len(), 1);
    }

    #[test]
    fn release_tracks_open_runs_and_does_not_infer_v7_delete_from_a_reused_wristband() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        conn.execute_batch(
            "INSERT INTO projects_projects (id,name,description,created_at_ms,updated_at_ms)
             VALUES ('old','Before','',0,0), ('current','After','',0,0);
             INSERT INTO projects_wristbands
                 (id,project_id,name,name_key,category,quantity,security_cut,status,created_at_ms,updated_at_ms)
             VALUES ('band','current','Band','band','',1,'left','in_progress',0,0);
             INSERT INTO dataset_issued_codes
                (code,wristband_id,project_id,source,status,issued_at_ms)
             VALUES ('OLD','band','old','manual','retired',0);
             INSERT INTO sync_pending_takes VALUES ('fixture-live-run','band',0);
             INSERT INTO system_settings VALUES ('studio.runProject:fixture-live-run','old');",
        ).unwrap();
        assert!(
            project_queue(&conn, "old")
                .unwrap()
                .0
                .contains("run:fixture-live-run")
        );
        assert!(!project_queue(&conn, "current").unwrap().1);
        enqueue_with_key(
            &conn,
            &uuid::Uuid::now_v7().to_string(),
            DELETE_FACTS,
            "band",
            &serde_json::json!({"wristbandId":"band"}),
        )
        .unwrap();
        for project in ["old", "current"] {
            assert!(project_queue(&conn, project).unwrap().0.contains("band"));
        }
    }

    #[test]
    fn offline_render_holds_the_project_and_a_parked_return_stays_retryable() {
        use kemxtri_projects::{ProjectInput, Projects, SecurityCutDto, WristbandInput};
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let projects = Projects::new(&conn, &SystemClock);
        let project = projects
            .create_project(ProjectInput {
                name: "Fixture".into(),
                description: String::new(),
            })
            .unwrap();
        let wristband = projects
            .add_wristband(
                &project.id,
                WristbandInput {
                    name: "Fixture".into(),
                    description: String::new(),
                    category: "Fixture".into(),
                    material: "Fixture".into(),
                    quantity: 1,
                    security_cut: SecurityCutDto::Left,
                },
            )
            .unwrap();
        let state = crate::state::AppState {
            db: Mutex::new(conn),
            data_dir: Default::default(),
            assets_dir: Default::default(),
            generation: Default::default(),
            keychain_id: "fixture".into(),
            default_server_url: "http://127.0.0.1:1",
        };
        crate::server_link::begin_run(&state, &wristband.id, "offline-run", &project.id, true)
            .unwrap();
        {
            let conn = state.lock_db().unwrap();
            assert!(
                project_queue(&conn, &project.id)
                    .unwrap()
                    .0
                    .contains("run:offline-run")
            );
            assert!(pending(&conn).unwrap().is_empty());
        }
        crate::server_link::undo_offline_run(&state, "offline-run");
        let return_id = {
            let conn = state.lock_db().unwrap();
            assert!(!project_queue(&conn, &project.id).unwrap().1);
            enqueue(
                &conn,
                PRODUCTION_EVENT,
                &wristband.id,
                &serde_json::json!({
                    "runKey":"parked-run","returnPending":1,"queueProjectId":project.id,
                }),
            )
            .unwrap();
            enqueue(
                &conn,
                PRODUCTION_RETURN,
                "run:parked-run",
                &serde_json::json!({
                    "runKey":"parked-run","queueProjectId":project.id,
                }),
            )
            .unwrap();
            let queued = pending(&conn).unwrap();
            let report = conn
                .query_row(
                    "SELECT id FROM sync_outbox WHERE kind=?1",
                    [PRODUCTION_EVENT],
                    |row| row.get(0),
                )
                .unwrap();
            refused(&conn, report, "fixture parked report").unwrap();
            refused(&conn, queued[0].id, "fixture").unwrap();
            assert!(discard(&conn, report).unwrap().is_none());
            queued[0].id
        };
        assert!(super::super::discard(&state, return_id).is_err());
        super::super::retry(&state, return_id).unwrap();
        let conn = state.lock_db().unwrap();
        assert!(project_queue(&conn, &project.id).unwrap().1);
        finish_production_return(&conn, return_id, "parked-run").unwrap();
        assert!(!project_queue(&conn, &project.id).unwrap().1);
    }

    #[test]
    fn ambiguous_legacy_exports_require_a_visible_return_decision() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        for (run, band) in [("keep-run", "keep-band"), ("return-run", "return-band")] {
            conn.execute(
                "INSERT INTO export_runs (id,wristband_id,project_id,scope,
                     first_row,last_row,first_sheet,last_sheet,generated_at_ms)
                 VALUES (?1,?2,'project','all',1,1,1,1,1)",
                params![run, band],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO sync_pending_takes VALUES (?1,?2,2)",
                params![run, band],
            )
            .unwrap();
            enqueue_with_key(
                &conn,
                &uuid::Uuid::now_v7().to_string(),
                PRODUCTION_EVENT,
                band,
                &serde_json::json!({"runKey":run,"queueProjectId":"project"}),
            )
            .unwrap();
        }
        let state = crate::state::AppState {
            db: Mutex::new(conn),
            data_dir: Default::default(),
            assets_dir: Default::default(),
            generation: Default::default(),
            keychain_id: "fixture".into(),
            default_server_url: "http://127.0.0.1:1",
        };
        crate::server_link::return_unfinished_runs(&state);
        let conn = state.lock_db().unwrap();
        let decisions = failed(&conn).unwrap();
        assert_eq!(decisions.len(), 2);
        assert!(
            decisions
                .iter()
                .all(|item| item.last_error.as_deref() == Some(CONFIRM_LEGACY_RETURN))
        );
        let keep = decisions
            .iter()
            .find(|item| item.body["runKey"] == "keep-run")
            .unwrap();
        let return_ = decisions
            .iter()
            .find(|item| item.body["runKey"] == "return-run")
            .unwrap();
        assert!(discard(&conn, keep.id).unwrap().is_some());
        assert!(retry(&conn, return_.id).unwrap());
        let ready = pending(&conn).unwrap();
        assert_eq!(
            ready
                .iter()
                .filter(|item| item.body["runKey"] == "return-run")
                .count(),
            1
        );
        assert!(
            ready
                .iter()
                .any(|item| item.kind == PRODUCTION_EVENT && item.body["runKey"] == "keep-run")
        );
        assert!(protected_failed_kind(&conn, return_.id).unwrap().is_none());
        refused(&conn, return_.id, "fixture").unwrap();
        assert_eq!(
            protected_failed_kind(&conn, return_.id).unwrap().as_deref(),
            Some(PRODUCTION_RETURN)
        );
        conn.execute("DELETE FROM sync_outbox WHERE kind = ?1 AND json_extract(body, '$.runKey') = 'return-run'", [PRODUCTION_EVENT]).unwrap();
        assert!(discard(&conn, return_.id).unwrap().is_none());
    }

    #[test]
    fn facts_wait_for_publication_and_production_ack() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        enqueue(
            &conn,
            WRISTBAND_FACTS,
            "band",
            &serde_json::json!({"id":"band"}),
        )
        .unwrap();
        enqueue(
            &conn,
            PRODUCTION_EVENT,
            "band",
            &serde_json::json!({"runKey":"run"}),
        )
        .unwrap();
        let rows = pending(&conn).unwrap();
        let event = rows[1].id;
        conn.execute("INSERT INTO sync_pending_takes VALUES ('run','band',0)", [])
            .unwrap();
        conn.execute(
            "INSERT INTO system_settings VALUES ('studio.runPublication:run','{}')",
            [],
        )
        .unwrap();
        assert!(claim(&conn, &rows[0]).unwrap().is_none());
        assert!(claim(&conn, &rows[1]).unwrap().is_none());
        conn.execute(
            "DELETE FROM system_settings WHERE key = 'studio.runPublication:run'",
            [],
        )
        .unwrap();
        assert!(claim(&conn, &rows[0]).unwrap().is_none());
        assert!(claim(&conn, &rows[1]).unwrap().is_some());
        refused(&conn, event, "published report still needs an ACK").unwrap();
        assert!(discard(&conn, event).unwrap().is_none());
        assert!(claim(&conn, &rows[0]).unwrap().is_none());
        let first_root = rows[1].key.clone();
        assert!(retry(&conn, event).unwrap());
        let report = pending(&conn).unwrap().pop().unwrap();
        assert_eq!(report.request_key(), format!("ob-{first_root}-1"));
        assert!(claim(&conn, &rows[1]).unwrap().is_none());
        assert!(claim(&conn, &report).unwrap().is_some());
        sent(&conn, event).unwrap();
        assert!(claim(&conn, &rows[0]).unwrap().is_some());
    }

    #[test]
    fn project_delete_waits_for_failed_children_and_bulk_retirement() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let root = uuid::Uuid::new_v4().to_string();
        enqueue_with_key(
            &conn,
            &root,
            DELETE_FACTS,
            "band",
            &serde_json::json!({"wristbandId":"band"}),
        )
        .unwrap();
        enqueue(
            &conn,
            CODES_RETIRE,
            "band",
            &serde_json::json!({"deleteRoot":root,"codes":null}),
        )
        .unwrap();
        enqueue(
            &conn,
            DELETE_FACTS,
            "project",
            &serde_json::json!({"projectId":"project","deleteDependencies":{"band":root}}),
        )
        .unwrap();
        let rows = pending(&conn).unwrap();
        refused(&conn, rows[0].id, "generation review").unwrap();
        assert!(claim(&conn, &rows[2]).unwrap().is_none());
        sent(&conn, rows[0].id).unwrap();
        assert!(claim(&conn, &rows[2]).unwrap().is_none());
        sent(&conn, rows[1].id).unwrap();
        assert!(claim(&conn, &rows[2]).unwrap().is_some());
    }

    #[test]
    fn restored_ids_supersede_unsent_deletes_but_keep_ambiguous_intents() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn, &all_migrations(), &SystemClock).unwrap();
        let (projects, bands) = (BTreeSet::from(["project"]), BTreeSet::from(["band"]));
        let children = ["band", "absent-band"].map(|band| {
            let root = uuid::Uuid::new_v4().to_string();
            enqueue_with_key(
                &conn,
                &root,
                DELETE_FACTS,
                band,
                &serde_json::json!({"wristbandId":band, "sourceProjectId":"project"}),
            )
            .unwrap();
            enqueue(
                &conn,
                CODES_RETIRE,
                band,
                &serde_json::json!({"deleteRoot":root,"codes":null}),
            )
            .unwrap();
            (band, root)
        });
        let dependencies = std::collections::BTreeMap::from(children);
        enqueue(
            &conn,
            DELETE_FACTS,
            "project",
            &serde_json::json!({"projectId":"project","deleteDependencies":dependencies}),
        )
        .unwrap();
        enqueue(
            &conn,
            DELETE_FACTS,
            "other",
            &serde_json::json!({"projectId":"other"}),
        )
        .unwrap();
        let snapshot = pending(&conn).unwrap();
        assert!(cancel_replaced_deletes(&conn, &projects, &bands).unwrap());
        let remaining = pending(&conn).unwrap();
        assert_eq!(
            remaining
                .iter()
                .map(|item| (item.kind.as_str(), item.scope.as_str()))
                .collect::<Vec<_>>(),
            [
                (DELETE_FACTS, "absent-band"),
                (CODES_RETIRE, "absent-band"),
                (DELETE_FACTS, "other")
            ]
        );
        for item in snapshot
            .iter()
            .filter(|item| matches!(item.scope.as_str(), "band" | "project"))
        {
            assert!(claim(&conn, item).unwrap().is_none());
        }
        // A replacement SQLite file can reuse an old row number. The
        // previously buffered delete must still be recognized as obsolete.
        conn.execute(
            "UPDATE sync_outbox SET id = ?1 WHERE scope = 'other'",
            [snapshot[0].id],
        )
        .unwrap();
        assert!(claim(&conn, &snapshot[0]).unwrap().is_none());
        enqueue(
            &conn,
            DELETE_FACTS,
            "band",
            &serde_json::json!({"wristbandId":"band"}),
        )
        .unwrap();
        let attempted = pending(&conn).unwrap().pop().unwrap();
        mark_delivery(&conn, attempted.id).unwrap();
        assert!(!cancel_replaced_deletes(&conn, &projects, &bands).unwrap());
        assert_eq!(pending(&conn).unwrap().len(), 4);
        sent(&conn, attempted.id).unwrap();
        let old_key = uuid::Uuid::now_v7().to_string();
        enqueue_with_key(
            &conn,
            &old_key,
            DELETE_FACTS,
            "project",
            &serde_json::json!({"projectId":"project"}),
        )
        .unwrap();
        assert!(!cancel_replaced_deletes(&conn, &projects, &bands).unwrap());
        assert_eq!(pending(&conn).unwrap().pop().unwrap().key, old_key);
    }
}
