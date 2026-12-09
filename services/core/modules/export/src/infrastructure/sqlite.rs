//! [`RunRepository`] over a borrowed SQLite connection.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::application::ports::{RunRecord, RunRepository};
use crate::domain::{RunRange, Scope};

pub(crate) struct SqliteRunRepository<'a>(&'a Connection);

impl<'a> SqliteRunRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }
}

const COLUMNS: &str = "id, wristband_id, project_id, scope, first_row, last_row, first_sheet,
    last_sheet, generated_at_ms";

fn invalid_run(message: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            message,
        )),
    )
}

fn record(r: &Row<'_>) -> rusqlite::Result<RunRecord> {
    let scope: String = r.get(3)?;
    let range = RunRange {
        first_row: r.get(4)?,
        last_row: r.get(5)?,
        first_sheet: r.get(6)?,
        last_sheet: r.get(7)?,
    };
    // Landed rows are revalidated on load: a crafted import/restore must not
    // smuggle ranges the write path would reject (or overflow consumers).
    let sheets = u64::from(range.last_sheet.wrapping_sub(range.first_sheet));
    let rows = u64::from(range.last_row.wrapping_sub(range.first_row));
    if !range.check() || range.last_row > 100_000 || sheets > rows {
        return Err(invalid_run(format!(
            "stored run range {}..{} rows, {}..{} sheets is out of bounds",
            range.first_row, range.last_row, range.first_sheet, range.last_sheet
        )));
    }
    Ok(RunRecord {
        id: r.get(0)?,
        wristband_id: r.get(1)?,
        project_id: r.get(2)?,
        scope: Scope::parse(&scope)
            .ok_or_else(|| invalid_run(format!("unknown stored run scope {scope}")))?,
        range,
        generated_at_ms: r.get(8)?,
    })
}

impl RunRepository for SqliteRunRepository<'_> {
    fn insert(&self, run: &RunRecord) -> Result<(), String> {
        self.0
            .execute(
                &format!("INSERT INTO export_runs ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"),
                params![
                    run.id,
                    run.wristband_id,
                    run.project_id,
                    run.scope.as_str(),
                    run.range.first_row,
                    run.range.last_row,
                    run.range.first_sheet,
                    run.range.last_sheet,
                    run.generated_at_ms
                ],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn latest(&self, wristband_id: &str) -> Result<Option<RunRecord>, String> {
        self.0
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM export_runs WHERE wristband_id = ?1
                     ORDER BY generated_at_ms DESC, id DESC LIMIT 1"
                ),
                [wristband_id],
                record,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    fn all(&self, wristband_id: &str) -> Result<Vec<RunRecord>, String> {
        let mut stmt = self
            .0
            .prepare(&format!(
                "SELECT {COLUMNS} FROM export_runs WHERE wristband_id = ?1
                 ORDER BY generated_at_ms, id"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([wristband_id], record)
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())
    }

    fn every(&self) -> Result<Vec<RunRecord>, String> {
        let mut stmt = self
            .0
            .prepare(&format!(
                "SELECT {COLUMNS} FROM export_runs ORDER BY generated_at_ms DESC, id DESC"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt.query_map([], record).map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())
    }

    fn since(&self, since_ms: i64) -> Result<Vec<RunRecord>, String> {
        let mut stmt = self
            .0
            .prepare(&format!(
                "SELECT {COLUMNS} FROM export_runs WHERE generated_at_ms >= ?1
                 ORDER BY generated_at_ms, id"
            ))
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([since_ms], record)
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())
    }

    fn delete_by_wristband(&self, wristband_id: &str) -> Result<(), String> {
        self.0
            .execute(
                "DELETE FROM export_runs WHERE wristband_id = ?1",
                [wristband_id],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    fn delete_by_project(&self, project_id: &str) -> Result<(), String> {
        self.0
            .execute(
                "DELETE FROM export_runs WHERE project_id = ?1",
                [project_id],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}
