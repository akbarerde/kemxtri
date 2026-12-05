//! The code registry, filled from Studio's `dataset_issued_codes`.
//!
//! The server registers each code once, globally; Studio's table keeps one
//! row per code *and wristband*. A code issued to two wristbands there (a
//! project imported next to its original) keeps its active row, else its
//! newest one.

use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{ImportCount, ImportError, Skipped};

pub(super) const TABLES: &[(&str, &str)] = &[("studio.issued_codes", "TRUE")];

/// Rows per insert statement (a round trip each, which a tunnel makes slow).
const BATCH: usize = 1000;

type CodeRow = (String, String, String, String, String, i64, Option<i64>);

/// Inserts the batch (a code already there keeps its row) and empties it;
/// returns the rows added.
fn insert(tx: &Tx<'_>, batch: &mut Vec<CodeRow>) -> Result<u64, ImportError> {
    if batch.is_empty() {
        return Ok(0);
    }
    let values: Vec<String> = (0..batch.len())
        .map(|row| {
            let cells: Vec<String> = (1..=7).map(|n| format!("${}", row * 7 + n)).collect();
            format!("({}, 'import')", cells.join(", "))
        })
        .collect();
    let mut params: Vec<&(dyn postgres::types::ToSql + Sync)> = Vec::new();
    for (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms) in
        batch.iter()
    {
        params.extend([
            code as &(dyn postgres::types::ToSql + Sync),
            wristband_id,
            project_id,
            source,
            status,
            issued_at_ms,
            retired_at_ms,
        ]);
    }
    let added = tx.execute(
        &format!(
            "INSERT INTO studio.issued_codes
                (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms, changed_by)
             VALUES {} ON CONFLICT (code) DO NOTHING",
            values.join(", ")
        ),
        &params,
    )?;
    batch.clear();
    Ok(added)
}

pub(super) fn import_codes(
    src: &Connection,
    tx: &Tx<'_>,
    _: &Audit,
) -> Result<ImportCount, ImportError> {
    let mut statement = src.prepare(
        "SELECT code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms
         FROM dataset_issued_codes
         ORDER BY code, status = 'active' DESC, issued_at_ms DESC, wristband_id",
    )?;
    let mut rows = statement.query([])?;
    let mut copied = 0;
    let mut total = 0;
    let mut batch: Vec<CodeRow> = Vec::new();
    while let Some(row) = rows.next()? {
        batch.push((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
        ));
        total += 1;
        if batch.len() == BATCH {
            copied += insert(tx, &mut batch)?;
        }
    }
    copied += insert(tx, &mut batch)?;
    let duplicates = total - copied;
    let mut skipped = Vec::new();
    if duplicates > 0 {
        skipped.push(Skipped {
            what: "issued_codes".into(),
            rows: duplicates,
            reason: "the same code was issued to another wristband; its active (else newest) row is kept".into(),
        });
    }
    Ok(ImportCount {
        module: "codes",
        tables: vec![("issued_codes", copied)],
        skipped,
    })
}
