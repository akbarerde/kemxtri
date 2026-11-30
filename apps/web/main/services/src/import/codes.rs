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
    while let Some(row) = rows.next()? {
        let (code, wristband_id, project_id, source, status): (
            String,
            String,
            String,
            String,
            String,
        ) = (
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        );
        total += 1;
        let issued_at_ms: i64 = row.get(5)?;
        let retired_at_ms: Option<i64> = row.get(6)?;
        copied += tx.execute(
            "INSERT INTO studio.issued_codes
                (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (code) DO NOTHING",
            &[
                &code,
                &wristband_id,
                &project_id,
                &source,
                &status,
                &issued_at_ms,
                &retired_at_ms,
            ],
        )?;
    }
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
