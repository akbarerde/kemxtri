//! [`DatasetRepository`] over a borrowed SQLite connection.

use rusqlite::{Connection, OptionalExtension, params};

use crate::application::ports::{DatasetRepository, IssuedCodeRow, Source, SourceRow};
use crate::domain::{Column, ColumnKind, column_name};

/// The most cells one stored row may hold past its columns, and the most
/// characters one stored cell may hold, on load.
const MAX_STORED_CELL_CHARS: usize = 1_000_000;
/// The most stored columns one wristband may load with.
const MAX_STORED_COLUMNS: usize = 50;
/// The most rows a stored source may claim.
const MAX_STORED_ROWS: u32 = 100_000;

pub(crate) struct SqliteDatasetRepository<'a>(&'a Connection);

impl<'a> SqliteDatasetRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }
}

fn text(e: rusqlite::Error) -> String {
    e.to_string()
}

/// A stored column row: `(name, kind, prefix, length, digits, start, value)`.
type ColumnRow = (
    String,
    String,
    Option<String>,
    Option<u32>,
    Option<u32>,
    Option<u32>,
    Option<String>,
);

fn column_from_row(row: ColumnRow) -> Result<Column, String> {
    let (name, kind, prefix, length, digits, start, value) = row;
    let missing = || format!("column {name} is missing a setting");
    // Landed rows go through the same domain constructors as caller input:
    // import/restore copy stored bytes verbatim, so load must revalidate.
    let kind = match kind.as_str() {
        "uid" => ColumnKind::uid(&prefix.ok_or_else(missing)?, length.ok_or_else(missing)?)
            .map_err(|e| e.to_string())?,
        "sequential" => ColumnKind::sequential(
            &prefix.ok_or_else(missing)?,
            digits.ok_or_else(missing)?,
            start.ok_or_else(missing)?,
        )
        .map_err(|e| e.to_string())?,
        "static" => {
            ColumnKind::static_text(&value.ok_or_else(missing)?).map_err(|e| e.to_string())?
        }
        "imported" => ColumnKind::Imported,
        other => return Err(format!("unknown column kind {other}")),
    };
    let name = column_name(&name).map_err(|e| e.to_string())?;
    Ok(Column { name, kind })
}

impl DatasetRepository for SqliteDatasetRepository<'_> {
    fn atomically<T, E: From<String>>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        // A savepoint, so it also works inside the caller's transaction.
        self.0
            .execute_batch("SAVEPOINT dataset_op")
            .map_err(|e| E::from(text(e)))?;
        match f() {
            Ok(value) => {
                self.0
                    .execute_batch("RELEASE dataset_op")
                    .map_err(|e| E::from(text(e)))?;
                Ok(value)
            }
            Err(error) => {
                let _ = self
                    .0
                    .execute_batch("ROLLBACK TO dataset_op; RELEASE dataset_op");
                Err(error)
            }
        }
    }

    fn source(&self, wristband_id: &str) -> Result<Option<SourceRow>, String> {
        let row = self
            .0
            .query_row(
                "SELECT project_id, kind, file_name, row_count
                 FROM dataset_sources WHERE wristband_id = ?1",
                [wristband_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, u32>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(text)?;
        let Some((project_id, kind, file_name, row_count)) = row else {
            return Ok(None);
        };
        if row_count > MAX_STORED_ROWS {
            return Err(format!(
                "stored row_count {row_count} exceeds the {MAX_STORED_ROWS} row maximum"
            ));
        }
        Ok(Some(SourceRow {
            project_id,
            kind: Source::parse(&kind).ok_or_else(|| format!("unknown data source {kind}"))?,
            file_name,
            row_count,
        }))
    }

    fn columns(&self, wristband_id: &str) -> Result<Vec<Column>, String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "SELECT name, kind, prefix, length, digits, start, value
                 FROM dataset_columns WHERE wristband_id = ?1 ORDER BY position",
            )
            .map_err(text)?;
        let rows = stmt
            .query_map([wristband_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(text)?
            .collect::<Result<Vec<ColumnRow>, _>>()
            .map_err(text)?;
        if rows.len() > MAX_STORED_COLUMNS {
            return Err(format!(
                "stored column set exceeds the {MAX_STORED_COLUMNS} column maximum"
            ));
        }
        rows.into_iter().map(column_from_row).collect()
    }

    fn rows(
        &self,
        wristband_id: &str,
        first: u32,
        last: u32,
    ) -> Result<Vec<(u32, Vec<String>)>, String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "SELECT no, cells FROM dataset_rows
                 WHERE wristband_id = ?1 AND no BETWEEN ?2 AND ?3 ORDER BY no",
            )
            .map_err(text)?;
        let rows = stmt
            .query_map(params![wristband_id, first, last], |r| {
                Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(text)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(text)?;
        let column_count: u32 = self
            .0
            .query_row(
                "SELECT COUNT(*) FROM dataset_columns WHERE wristband_id = ?1",
                [wristband_id],
                |r| r.get(0),
            )
            .map_err(text)?;
        rows.into_iter()
            .map(|(no, json)| {
                let cells: Vec<String> =
                    serde_json::from_str(&json).map_err(|e| format!("row {no} cells: {e}"))?;
                if cells.len() as u32 > column_count {
                    return Err(format!(
                        "row {no} has {} cells for {column_count} columns",
                        cells.len()
                    ));
                }
                if cells
                    .iter()
                    .any(|c| c.chars().count() > MAX_STORED_CELL_CHARS)
                {
                    return Err(format!(
                        "row {no} has a cell over {MAX_STORED_CELL_CHARS} characters"
                    ));
                }
                Ok((no, cells))
            })
            .collect()
    }

    fn replace(
        &self,
        wristband_id: &str,
        source: &SourceRow,
        columns: &[Column],
        now_ms: i64,
    ) -> Result<(), String> {
        for table in ["dataset_rows", "dataset_columns", "dataset_sources"] {
            self.0
                .execute(
                    &format!("DELETE FROM {table} WHERE wristband_id = ?1"),
                    [wristband_id],
                )
                .map_err(text)?;
        }
        self.0
            .execute(
                "INSERT INTO dataset_sources
                    (wristband_id, project_id, kind, file_name, row_count, updated_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    wristband_id,
                    source.project_id,
                    source.kind.as_str(),
                    source.file_name,
                    source.row_count,
                    now_ms
                ],
            )
            .map_err(text)?;
        let mut stmt = self
            .0
            .prepare_cached(
                "INSERT INTO dataset_columns
                    (wristband_id, position, name, kind, prefix, length, digits, start, value)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )
            .map_err(text)?;
        for (position, column) in columns.iter().enumerate() {
            let (kind, prefix, length, digits, start, value) = match &column.kind {
                ColumnKind::Uid { prefix, length } => (
                    "uid",
                    Some(prefix.as_str()),
                    Some(*length),
                    None,
                    None,
                    None,
                ),
                ColumnKind::Sequential {
                    prefix,
                    digits,
                    start,
                } => (
                    "sequential",
                    Some(prefix.as_str()),
                    None,
                    Some(*digits),
                    Some(*start),
                    None,
                ),
                ColumnKind::Static { value } => {
                    ("static", None, None, None, None, Some(value.as_str()))
                }
                ColumnKind::Imported => ("imported", None, None, None, None, None),
            };
            stmt.execute(params![
                wristband_id,
                position as u32,
                column.name,
                kind,
                prefix,
                length,
                digits,
                start,
                value
            ])
            .map_err(text)?;
        }
        Ok(())
    }

    fn set_row_count(&self, wristband_id: &str, rows: u32, now_ms: i64) -> Result<(), String> {
        self.0
            .execute(
                "UPDATE dataset_sources SET row_count = ?2, updated_at_ms = ?3
                 WHERE wristband_id = ?1",
                params![wristband_id, rows, now_ms],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn insert_rows(
        &self,
        wristband_id: &str,
        first_no: u32,
        rows: &[Vec<String>],
    ) -> Result<(), String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "INSERT INTO dataset_rows (wristband_id, no, cells) VALUES (?1, ?2, ?3)",
            )
            .map_err(text)?;
        for (i, cells) in rows.iter().enumerate() {
            let json = serde_json::to_string(cells).map_err(|e| e.to_string())?;
            stmt.execute(params![wristband_id, first_no + i as u32, json])
                .map_err(text)?;
        }
        Ok(())
    }

    fn delete_rows_from(
        &self,
        wristband_id: &str,
        from_no: u32,
    ) -> Result<Vec<Vec<String>>, String> {
        let removed: Vec<Vec<String>> = self
            .rows(wristband_id, from_no, u32::MAX)?
            .into_iter()
            .map(|(_, cells)| cells)
            .collect();
        self.0
            .execute(
                "DELETE FROM dataset_rows WHERE wristband_id = ?1 AND no >= ?2",
                params![wristband_id, from_no],
            )
            .map_err(text)?;
        Ok(removed)
    }

    fn ever_issued(&self, code: &str) -> Result<bool, String> {
        let mut stmt = self
            .0
            .prepare_cached("SELECT 1 FROM dataset_issued_codes WHERE code = ?1 LIMIT 1")
            .map_err(text)?;
        stmt.exists([code]).map_err(text)
    }

    fn issue(
        &self,
        codes: &[String],
        wristband_id: &str,
        project_id: &str,
        now_ms: i64,
    ) -> Result<(), String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "INSERT INTO dataset_issued_codes
                    (code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms)
                 VALUES (?1, ?2, ?3, 'generated', 'active', ?4, NULL)",
            )
            .map_err(text)?;
        for code in codes {
            stmt.execute(params![code, wristband_id, project_id, now_ms])
                .map_err(text)?;
        }
        Ok(())
    }

    fn retire(&self, wristband_id: &str, codes: &[String], now_ms: i64) -> Result<(), String> {
        let mut stmt = self
            .0
            .prepare_cached(
                "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?3
                 WHERE code = ?1 AND wristband_id = ?2 AND status = 'active'",
            )
            .map_err(text)?;
        for code in codes {
            stmt.execute(params![code, wristband_id, now_ms])
                .map_err(text)?;
        }
        Ok(())
    }

    fn retire_all(&self, wristband_id: &str, now_ms: i64) -> Result<(), String> {
        self.0
            .execute(
                "UPDATE dataset_issued_codes SET status = 'retired', retired_at_ms = ?2
                 WHERE wristband_id = ?1 AND status = 'active'",
                params![wristband_id, now_ms],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn active_codes(&self, wristband_id: &str) -> Result<Vec<(String, bool)>, String> {
        let mut stmt = self
            .0
            .prepare(
                "SELECT code, source = 'generated' FROM dataset_issued_codes
             WHERE wristband_id = ?1 AND status = 'active' ORDER BY code",
            )
            .map_err(text)?;
        let rows = stmt
            .query_map([wristband_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(text)?;
        rows.collect::<Result<_, _>>().map_err(text)
    }

    fn active_count(&self) -> Result<u32, String> {
        self.0
            .query_row(
                "SELECT COUNT(*) FROM dataset_issued_codes WHERE status = 'active'",
                [],
                |r| r.get(0),
            )
            .map_err(text)
    }

    fn search_codes(&self, needle: &str, limit: u32) -> Result<Vec<IssuedCodeRow>, String> {
        let mut stmt = self
            .0
            .prepare(
                "SELECT code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms
                 FROM dataset_issued_codes WHERE instr(upper(code), ?1) > 0
                 ORDER BY code = ?1 DESC, status = 'active' DESC, code, issued_at_ms DESC
                 LIMIT ?2",
            )
            .map_err(text)?;
        let rows = stmt
            .query_map(params![needle, limit], |r| {
                Ok(IssuedCodeRow {
                    code: r.get(0)?,
                    wristband_id: r.get(1)?,
                    project_id: r.get(2)?,
                    source: r.get(3)?,
                    status: r.get(4)?,
                    issued_at_ms: r.get(5)?,
                    retired_at_ms: r.get(6)?,
                })
            })
            .map_err(text)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(text)
    }

    fn code_row(&self, wristband_id: &str, code: &str) -> Result<Option<u32>, String> {
        // Cells are a JSON array of strings: the code as one whole cell.
        let cell = serde_json::to_string(code).map_err(|e| e.to_string())?;
        self.0
            .query_row(
                "SELECT no FROM dataset_rows WHERE wristband_id = ?1 AND instr(cells, ?2) > 0
                 ORDER BY no LIMIT 1",
                params![wristband_id, cell],
                |r| r.get(0),
            )
            .optional()
            .map_err(text)
    }

    fn code_counts(&self) -> Result<(u32, u32), String> {
        self.0
            .query_row(
                "SELECT COALESCE(SUM(status = 'active'), 0), COALESCE(SUM(status = 'retired'), 0)
                 FROM dataset_issued_codes",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(text)
    }

    fn issued_elsewhere(&self, wristband_ids: &[String]) -> Result<u32, String> {
        if wristband_ids.is_empty() {
            return Ok(0);
        }
        let list = vec!["?"; wristband_ids.len()].join(", ");
        let sql = format!(
            "SELECT COUNT(DISTINCT a.code) FROM dataset_issued_codes a
             WHERE a.status = 'active' AND a.wristband_id IN ({list})
               AND EXISTS (SELECT 1 FROM dataset_issued_codes b
                           WHERE b.code = a.code AND b.wristband_id NOT IN ({list}))"
        );
        let params = wristband_ids.iter().chain(wristband_ids);
        self.0
            .query_row(&sql, rusqlite::params_from_iter(params), |r| r.get(0))
            .map_err(text)
    }

    fn locked_at(&self, wristband_id: &str) -> Result<Option<i64>, String> {
        self.0
            .query_row(
                "SELECT locked_at_ms FROM dataset_locks WHERE wristband_id = ?1",
                [wristband_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(text)
    }

    fn is_export_locked(&self, wristband_id: &str) -> Result<bool, String> {
        self.0.query_row(
            "SELECT EXISTS (SELECT 1 FROM dataset_locks WHERE wristband_id = ?1 AND exported = 1)",
            [wristband_id],
            |row| row.get(0),
        ).map_err(text)
    }

    fn set_lock(&self, wristband_id: &str, lock: Option<bool>, now_ms: i64) -> Result<(), String> {
        match lock {
            Some(exported) => self.0.execute(
                "INSERT INTO dataset_locks (wristband_id, locked_at_ms, exported) VALUES (?1, ?2, ?3)
                 ON CONFLICT (wristband_id) DO UPDATE SET locked_at_ms = excluded.locked_at_ms, exported = excluded.exported",
                params![wristband_id, now_ms, exported],
            ),
            None => self.0.execute(
                "DELETE FROM dataset_locks WHERE wristband_id = ?1",
                [wristband_id],
            ),
        }
        .map_err(text)?;
        self.0
            .execute(
                "INSERT INTO dataset_lock_events (wristband_id, action, at_ms) VALUES (?1, ?2, ?3)",
                params![
                    wristband_id,
                    if lock.is_some() { "lock" } else { "unlock" },
                    now_ms
                ],
            )
            .map(|_| ())
            .map_err(text)
    }

    fn forget(&self, wristband_id: &str) -> Result<(), String> {
        for table in [
            "dataset_rows",
            "dataset_columns",
            "dataset_sources",
            "dataset_locks",
            "dataset_lock_events",
        ] {
            self.0
                .execute(
                    &format!("DELETE FROM {table} WHERE wristband_id = ?1"),
                    [wristband_id],
                )
                .map_err(text)?;
        }
        Ok(())
    }
}
