//! Codes, tracked on this PC. Imported and manual codes (QR payloads and
//! sequential numbers) are noted when data is entered; a code another
//! wristband on this PC already has marks the wristband as clashing:
//! Generate is refused until its codes change. Generated (UID) codes are
//! drawn and tracked by the dataset module itself.

use std::collections::{BTreeSet, HashSet};

use kemxtri_dataset::{ColumnKindDto, DataSourceDto, Datasets};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_merge::{ElementKindDto, Layouts};
use kemxtri_projects::Projects;
use rusqlite::{Connection, OptionalExtension, params};

use crate::error::CommandError;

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
) -> Result<(&'static str, HashSet<String>, HashSet<String>), CommandError> {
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
        return Ok((source, HashSet::new(), HashSet::new()));
    }
    let mut codes = HashSet::new();
    let mut duplicates = HashSet::new();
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
                    if !codes.insert(cell.clone()) {
                        duplicates.insert(cell.clone());
                    }
                }
            }
        }
        offset += ROWS_PAGE;
    }
    Ok((source, codes, duplicates))
}

/// Tracks the wristband's entered codes locally: retires codes that are
/// gone, records new ones, and refreshes its clashes against the codes
/// other wristbands on this PC still hold.
pub fn note_entered(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let project_id = Projects::new(conn, &SystemClock)
        .get_wristband(wristband_id)?
        .project_id;
    let now = SystemClock.now_unix_ms();
    let (source, fresh, duplicates) = entered_codes(conn, wristband_id)?;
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
    let gone: Vec<String> = known.difference(&fresh).cloned().collect();
    for code in &gone {
        conn.execute(
            "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?3
             WHERE code = ?1 AND wristband_id = ?2 AND source IN ('imported', 'manual') AND status = 'active'",
            params![code, wristband_id, now],
        )
        .map_err(storage)?;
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
    // Clashes are local now: a code still active on another wristband
    // here clashes with this one (and, when that wristband is noted,
    // with it too).
    conn.execute(
        "INSERT OR IGNORE INTO dataset_code_clashes (wristband_id, code)
         SELECT ?1, current.code FROM dataset_issued_codes AS current
         WHERE current.wristband_id = ?1 AND current.status = 'active'
           AND EXISTS (
             SELECT 1 FROM dataset_issued_codes AS other
             WHERE other.code = current.code AND current.code <> ''
               AND other.wristband_id <> ?1 AND other.status = 'active'
           )",
        [wristband_id],
    )
    .map_err(storage)?;
    // The same entered code on two rows of this wristband is issued twice
    // by printing alone: clash it with itself so Generate refuses.
    for code in &duplicates {
        conn.execute(
            "INSERT OR IGNORE INTO dataset_code_clashes (wristband_id, code) VALUES (?1, ?2)",
            params![wristband_id, code],
        )
        .map_err(storage)?;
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

/// Retires the wristband's codes and drops its clashes, as part of
/// deleting the wristband.
pub fn delete(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let active_codes: Vec<String> = {
        let mut statement = conn
            .prepare(
                "SELECT code FROM dataset_issued_codes
                 WHERE wristband_id = ?1 AND status = 'active'",
            )
            .map_err(storage)?;
        statement
            .query_map([wristband_id], |row| row.get(0))
            .map_err(storage)?
            .collect::<Result<_, _>>()
            .map_err(storage)?
    };
    conn.execute(
        "DELETE FROM dataset_code_clashes WHERE wristband_id = ?1",
        [wristband_id],
    )?;
    conn.execute(
        "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?2
         WHERE wristband_id = ?1 AND status = 'active'",
        params![wristband_id, SystemClock.now_unix_ms()],
    )
    .map_err(storage)?;
    // Survivors clashing only with the deleted holder are clear now: drop
    // those clash rows too, or they travel stale in backups/exports.
    for code in &active_codes {
        let still_active = conn
            .query_row(
                "SELECT 1 FROM dataset_issued_codes
                 WHERE code = ?1 AND status = 'active' AND wristband_id <> ?2",
                params![code, wristband_id],
                |_| Ok(()),
            )
            .optional()
            .map_err(storage)?
            .is_some();
        if !still_active {
            conn.execute("DELETE FROM dataset_code_clashes WHERE code = ?1", [code])
                .map_err(storage)?;
        }
    }
    Ok(())
}

/// Generate is refused while the wristband holds a code another wristband has.
pub fn ensure_no_clash(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let count = clashes(conn, wristband_id)?.len();
    if count == 0 {
        return Ok(());
    }
    Err(CommandError::validation(
        "codes",
        kemxtri_kernel::message::Message::new("error.generate.codeClash").with("count", count),
    ))
}
