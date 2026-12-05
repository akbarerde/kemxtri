//! Codes across PCs. The server registers every code once, for every PC.
//!
//! - **Generated** codes are registered as they are drawn (the dataset
//!   module draws against the registry), so they need the server.
//! - **Imported and manual** codes (QR payloads and sequential numbers)
//!   are noted locally and sent to the server at check-in.
//!   A code another wristband already has marks the wristband as clashing:
//!   Generate is refused until its codes change.

use std::collections::{BTreeSet, HashSet};

use kemxtri_dataset::{ColumnKindDto, DataSourceDto, Datasets};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_kernel::message::Message;
use kemxtri_merge::{ElementKindDto, Layouts};
use kemxtri_projects::Projects;
use rusqlite::{Connection, params};

use crate::error::CommandError;
use crate::server_link::{self, CODES_PER_CALL, Link};
use crate::state::AppState;

const ROWS_PAGE: u32 = 1_000;

fn storage(error: rusqlite::Error) -> CommandError {
    CommandError::from(error)
}

/// The columns of the wristband's data that a QR code reads.
fn qr_columns(conn: &Connection, wristband_id: &str) -> Result<BTreeSet<String>, CommandError> {
    Ok(Layouts::new(conn, &SystemClock)
        .get(wristband_id)?
        .elements
        .into_iter()
        .filter(|element| matches!(element.kind, ElementKindDto::Qr { .. }))
        .map(|element| element.column.to_lowercase())
        .collect())
}

/// The distinct, non-empty values used for QR elements or numbered rows.
/// UID columns are already registered when drawn.
fn entered_codes(
    conn: &Connection,
    wristband_id: &str,
) -> Result<(&'static str, HashSet<String>), CommandError> {
    let datasets = Datasets::new(conn, &SystemClock);
    let data = datasets.data(wristband_id)?;
    let source = if data.source == Some(DataSourceDto::Imported) {
        "imported"
    } else {
        "manual"
    };
    let wanted = qr_columns(conn, wristband_id)?;
    let positions: Vec<usize> = data
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| match column.kind {
            ColumnKindDto::Uid { .. } => false,
            ColumnKindDto::Sequential { .. } => true,
            _ => wanted.contains(&column.name.to_lowercase()),
        })
        .map(|(index, _)| index)
        .collect();
    if positions.is_empty() {
        return Ok((source, HashSet::new()));
    }
    let mut codes = HashSet::new();
    let mut offset = 0;
    while offset < data.row_count {
        let page = datasets.rows(wristband_id, offset, ROWS_PAGE)?;
        if page.rows.is_empty() {
            break;
        }
        for row in &page.rows {
            for &position in &positions {
                if let Some(cell) = row.cells.get(position)
                    && !cell.is_empty()
                {
                    codes.insert(cell.clone());
                }
            }
        }
        offset += ROWS_PAGE;
    }
    Ok((source, codes))
}

/// Tracks the codes pending check-in and clears clashes only for codes
/// actually removed from the wristband. Works offline.
pub fn note_entered(
    state: &AppState,
    conn: &Connection,
    wristband_id: &str,
) -> Result<(), CommandError> {
    let project_id = Projects::new(conn, &SystemClock)
        .get_wristband(wristband_id)?
        .project_id;
    let now = SystemClock.now_unix_ms();
    let (source, fresh) = entered_codes(conn, wristband_id)?;
    let known: Vec<String> = {
        let mut statement = conn
            .prepare(
                "SELECT code FROM dataset_issued_codes
                 WHERE wristband_id = ?1 AND source IN ('imported', 'manual') AND status = 'active'",
            )
            .map_err(storage)?;
        statement
            .query_map([wristband_id], |row| row.get(0))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)?
    };
    let known: HashSet<String> = known.into_iter().collect();
    let reactivated: Vec<_> = fresh.difference(&known).map(String::as_str).collect();
    guard_reactivation(conn, wristband_id, &reactivated)?;
    let gone: Vec<String> = known.difference(&fresh).cloned().collect();
    for code in &gone {
        conn.execute(
            "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?3
             WHERE code = ?1 AND wristband_id = ?2 AND source IN ('imported', 'manual') AND status = 'active'",
            params![code, wristband_id, now],
        )
        .map_err(storage)?;
    }
    if !gone.is_empty() {
        let link = Link::open(state).ok();
        server_link::queue_retirement(conn, wristband_id, Some(&gone), link.as_ref())?;
    }
    let mut insert = conn
        .prepare(
            "INSERT INTO dataset_issued_codes
                (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms)
             VALUES (?1, ?2, ?3, ?4, 'active', ?5, NULL)
             ON CONFLICT (code, wristband_id) DO UPDATE SET
                status = 'active', retired_at_ms = NULL, source = excluded.source
             WHERE dataset_issued_codes.source <> 'generated'",
        )
        .map_err(storage)?;
    for code in fresh.difference(&known) {
        insert
            .execute(params![code, wristband_id, project_id, source, now])
            .map_err(storage)?;
    }
    conn.execute(
        "DELETE FROM dataset_code_clashes
         WHERE wristband_id = ?1 AND code NOT IN (
            SELECT code FROM dataset_issued_codes WHERE wristband_id = ?1 AND status = 'active'
         )",
        [wristband_id],
    )
    .map_err(storage)?;
    Ok(())
}

pub(crate) fn guard_reactivation(
    conn: &Connection,
    wristband_id: &str,
    codes: &[&str],
) -> Result<(), CommandError> {
    if crate::sync::outbox::retirement_in_flight(conn, wristband_id, codes)? {
        return Err(CommandError::conflict(
            "wristbandId",
            Message::new("error.studio.retirementInFlight"),
        ));
    }
    Ok(())
}

pub(crate) fn guard_restored_codes(
    live: &Connection,
    restored: &Connection,
) -> Result<(), CommandError> {
    let mut bands =
        live.prepare("SELECT DISTINCT scope FROM sync_outbox WHERE kind = 'codesRetire'")?;
    let mut codes = restored.prepare(
        "SELECT code FROM dataset_issued_codes WHERE wristband_id = ?1 AND status = 'active'",
    )?;
    for band in bands.query_map([], |row| row.get::<_, String>(0))? {
        let band = band?;
        let active = codes
            .query_map([&band], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let active: Vec<_> = active.iter().map(String::as_str).collect();
        guard_reactivation(live, &band, &active)?;
    }
    Ok(())
}

/// Sends the wristband's imported and manual codes to the server (at
/// check-in). Codes another wristband already has are remembered: the
/// wristband then refuses Generate until its codes change.
fn register_pending(state: &AppState, link: &Link, wristband_id: &str) -> Result<(), CommandError> {
    let (project_id, pending): (String, Vec<(String, String)>) = {
        let conn = state.lock_db()?;
        let tx = conn.unchecked_transaction()?;
        note_entered(state, &tx, wristband_id)?;
        let project_id = Projects::new(&tx, &SystemClock)
            .get_wristband(wristband_id)?
            .project_id;
        let mut statement = tx
            .prepare(
                "SELECT code, source FROM dataset_issued_codes
                 WHERE wristband_id = ?1 AND status = 'active'
                 ORDER BY source, code",
            )
            .map_err(storage)?;
        let pending = statement
            .query_map([wristband_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)?;
        drop(statement);
        tx.commit()?;
        (project_id, pending)
    };
    let mut taken: Vec<String> = Vec::new();
    for source in ["generated", "imported", "manual"] {
        let codes: Vec<String> = pending
            .iter()
            .filter(|(_, code_source)| code_source == source)
            .map(|(code, _)| code.clone())
            .collect();
        for chunk in codes.chunks(CODES_PER_CALL) {
            taken.extend(server_link::register_codes(
                link,
                wristband_id,
                &project_id,
                source,
                chunk,
            )?);
        }
    }
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction().map_err(storage)?;
    tx.execute(
        "DELETE FROM dataset_code_clashes WHERE wristband_id = ?1",
        [wristband_id],
    )
    .map_err(storage)?;
    for code in &taken {
        tx.execute(
            "INSERT OR IGNORE INTO dataset_code_clashes (wristband_id, code)
             SELECT ?1, ?2 WHERE EXISTS (
                 SELECT 1 FROM dataset_issued_codes
                 WHERE wristband_id = ?1 AND code = ?2 AND status = 'active'
             )",
            params![wristband_id, code],
        )
        .map_err(storage)?;
    }
    tx.commit().map_err(storage)?;
    Ok(())
}

/// Registers the imported and manual codes of every wristband of the
/// project (before its bundle is written).
pub(crate) fn register_project(
    state: &AppState,
    link: &Link,
    project_id: &str,
) -> Result<(), CommandError> {
    let wristbands: Vec<String> = {
        let conn = state.lock_db()?;
        Projects::new(&conn, &SystemClock)
            .list_wristbands(Some(project_id))?
            .into_iter()
            .map(|wristband| wristband.id)
            .collect()
    };
    for id in wristbands {
        register_pending(state, link, &id)?;
    }
    Ok(())
}

/// The codes of the wristband that another wristband already has.
pub fn clashes(conn: &Connection, wristband_id: &str) -> Result<Vec<String>, CommandError> {
    let mut statement = conn
        .prepare("SELECT code FROM dataset_code_clashes WHERE wristband_id = ?1 ORDER BY code")
        .map_err(storage)?;
    statement
        .query_map([wristband_id], |row| row.get(0))
        .map_err(storage)?
        .collect::<Result<_, _>>()
        .map_err(storage)
}

pub fn delete(
    conn: &Connection,
    wristband_id: &str,
    project_id: &str,
    delete_root: &str,
) -> Result<(), CommandError> {
    conn.execute(
        "DELETE FROM dataset_code_clashes WHERE wristband_id = ?1",
        [wristband_id],
    )?;
    server_link::retire_codes(conn, wristband_id, project_id, delete_root)
}

/// Generate is refused while the wristband holds a code another wristband has.
pub fn ensure_no_clash(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let count = clashes(conn, wristband_id)?.len();
    if count == 0 {
        return Ok(());
    }
    Err(CommandError::validation(
        "codes",
        Message::new("error.generate.codeClash").with("count", count),
    ))
}
