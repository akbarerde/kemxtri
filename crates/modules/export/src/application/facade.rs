//! The public use cases of the export module.

use kemxtri_kernel::clock::Clock;
use kemxtri_kernel::uuid::Uuid;
use rusqlite::Connection;

use super::dto::{DayTotals, RunDto, RunInput, ScopeDto};
use super::error::ExportsError;
use super::ports::{RunRecord, RunRepository};
use crate::domain::{RunRange, Scope, local_date};
use crate::infrastructure::sqlite::SqliteRunRepository;

/// Export use cases over one SQLite connection.
pub struct Exports<'a> {
    repo: SqliteRunRepository<'a>,
    clock: &'a dyn Clock,
}

impl<'a> Exports<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]).
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqliteRunRepository::new(conn),
            clock,
        }
    }

    /// Records a finished run, stamped now.
    pub fn record(&self, input: RunInput) -> Result<RunDto, ExportsError> {
        let range = RunRange {
            first_row: input.first_row,
            last_row: input.last_row,
            first_sheet: input.first_sheet,
            last_sheet: input.last_sheet,
        };
        if !range.check() {
            return Err(ExportsError::Invalid {
                field: "range",
                message: "A run needs at least one row and one sheet.".to_owned(),
            });
        }
        let record = RunRecord {
            id: Uuid::now_v7().to_string(),
            wristband_id: input.wristband_id,
            project_id: input.project_id,
            scope: match input.scope {
                ScopeDto::All => Scope::All,
                ScopeDto::NewRows => Scope::NewRows,
            },
            range,
            generated_at_ms: self.clock.now_unix_ms(),
        };
        self.repo.insert(&record).map_err(ExportsError::Storage)?;
        Ok(to_dto(record))
    }

    /// The wristband's newest run, if any.
    pub fn latest(&self, wristband_id: &str) -> Result<Option<RunDto>, ExportsError> {
        Ok(self
            .repo
            .latest(wristband_id)
            .map_err(ExportsError::Storage)?
            .map(to_dto))
    }

    /// Sheets generated at or after `since_ms`.
    pub fn sheets_since(&self, since_ms: i64) -> Result<u32, ExportsError> {
        Ok(self
            .repo
            .since(since_ms)
            .map_err(ExportsError::Storage)?
            .iter()
            .map(|r| r.range.sheets())
            .sum())
    }

    /// Sheets and rows per local day (`utc_offset_minutes` east of UTC)
    /// since `since_ms`, oldest day first; days without runs are left out.
    pub fn per_day(
        &self,
        since_ms: i64,
        utc_offset_minutes: i32,
    ) -> Result<Vec<DayTotals>, ExportsError> {
        let mut days: Vec<DayTotals> = Vec::new();
        for run in self.repo.since(since_ms).map_err(ExportsError::Storage)? {
            let date = local_date(run.generated_at_ms, utc_offset_minutes);
            match days.iter_mut().find(|d| d.date == date) {
                Some(day) => {
                    day.sheets += run.range.sheets();
                    day.rows += run.range.rows();
                }
                None => days.push(DayTotals {
                    date,
                    sheets: run.range.sheets(),
                    rows: run.range.rows(),
                }),
            }
        }
        days.sort_by(|a, b| a.date.cmp(&b.date));
        Ok(days)
    }
}

fn to_dto(r: RunRecord) -> RunDto {
    RunDto {
        id: r.id,
        wristband_id: r.wristband_id,
        project_id: r.project_id,
        scope: match r.scope {
            Scope::All => ScopeDto::All,
            Scope::NewRows => ScopeDto::NewRows,
        },
        first_row: r.range.first_row,
        last_row: r.range.last_row,
        first_sheet: r.range.first_sheet,
        last_sheet: r.range.last_sheet,
        generated_at_ms: r.generated_at_ms as f64,
    }
}
