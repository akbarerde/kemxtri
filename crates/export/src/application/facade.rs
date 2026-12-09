//! The public use cases of the export module.

use kemxtri_kernel::clock::{Clock, js_timestamp_ms};
use kemxtri_kernel::message::Message;
use kemxtri_kernel::uuid::Uuid;
use rusqlite::Connection;

use super::dto::{DayTotals, PrintedSheet, RunDto, RunInput, ScopeDto};
use super::error::ExportsError;
use super::ports::{RunRecord, RunRepository};
use crate::domain::{RunRange, Scope, local_date, printed_layout, sheet_rows};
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
                message: Message::new("error.generate.range"),
            });
        }
        let record = RunRecord {
            id: Uuid::now_v7().to_string(),
            wristband_id: input.wristband_id,
            project_id: input.project_id,
            scope: match input.scope {
                ScopeDto::All => Scope::All,
                ScopeDto::NewRows => Scope::NewRows,
                ScopeDto::Reprint => Scope::Reprint,
            },
            range,
            generated_at_ms: self.clock.now_unix_ms(),
        };
        self.repo.insert(&record).map_err(ExportsError::Storage)?;
        Ok(to_dto(record))
    }

    /// Every run on this PC, newest first, including those of deleted
    /// wristbands (runs are history).
    pub fn all_runs(&self) -> Result<Vec<RunDto>, ExportsError> {
        Ok(self
            .repo
            .every()
            .map_err(ExportsError::Storage)?
            .into_iter()
            .map(to_dto)
            .collect())
    }

    /// The wristband's newest run, if any.
    pub fn latest(&self, wristband_id: &str) -> Result<Option<RunDto>, ExportsError> {
        Ok(self
            .repo
            .latest(wristband_id)
            .map_err(ExportsError::Storage)?
            .map(to_dto))
    }

    /// The last run of the printed output (see [`Self::printed_sheets`]):
    /// where "New rows only" continues from. Reprints are left out.
    pub fn last_printed(&self, wristband_id: &str) -> Result<Option<RunDto>, ExportsError> {
        let runs = self.repo.all(wristband_id).map_err(ExportsError::Storage)?;
        let pairs: Vec<(Scope, RunRange)> = runs.iter().map(|r| (r.scope, r.range)).collect();
        let Some(last) = printed_layout(&pairs).last().copied() else {
            return Ok(None);
        };
        // The newest run with that range that isn't a reprint.
        Ok(runs
            .into_iter()
            .rev()
            .find(|r| r.scope != Scope::Reprint && r.range == last)
            .map(to_dto))
    }

    /// The rows on sheets `first..=last` as they were printed: the newest
    /// "All rows" run and the "New rows only" runs after it, `per_sheet` to
    /// a sheet. `None` when a sheet in the range was never printed.
    pub fn printed_sheets(
        &self,
        wristband_id: &str,
        first: u32,
        last: u32,
        per_sheet: u32,
    ) -> Result<Option<Vec<PrintedSheet>>, ExportsError> {
        let runs = self.repo.all(wristband_id).map_err(ExportsError::Storage)?;
        let pairs: Vec<(Scope, RunRange)> = runs.iter().map(|r| (r.scope, r.range)).collect();
        let layout = printed_layout(&pairs);
        if first == 0 || first > last || per_sheet == 0 {
            return Ok(None);
        }
        Ok((first..=last)
            .map(|sheet| {
                sheet_rows(&layout, sheet, per_sheet).map(|(first_row, last_row)| PrintedSheet {
                    sheet,
                    first_row,
                    last_row,
                })
            })
            .collect())
    }

    /// Sheets generated at or after `since_ms`.
    pub fn sheets_since(&self, since_ms: i64) -> Result<u32, ExportsError> {
        Ok(self
            .repo
            .since(since_ms)
            .map_err(ExportsError::Storage)?
            .iter()
            .fold(0u32, |total, r| total.saturating_add(r.range.sheets())))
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
                    day.sheets = day.sheets.saturating_add(run.range.sheets());
                    day.rows = day.rows.saturating_add(run.range.rows());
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

    /// Removes all recorded runs for `wristband_id`.
    pub fn remove_wristband(&self, wristband_id: &str) -> Result<(), ExportsError> {
        self.repo
            .delete_by_wristband(wristband_id)
            .map_err(ExportsError::Storage)
    }

    /// Removes all recorded runs for `project_id`.
    pub fn remove_project(&self, project_id: &str) -> Result<(), ExportsError> {
        self.repo
            .delete_by_project(project_id)
            .map_err(ExportsError::Storage)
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
            Scope::Reprint => ScopeDto::Reprint,
        },
        first_row: r.range.first_row,
        last_row: r.range.last_row,
        first_sheet: r.range.first_sheet,
        last_sheet: r.range.last_sheet,
        generated_at_ms: js_timestamp_ms(r.generated_at_ms),
    }
}
