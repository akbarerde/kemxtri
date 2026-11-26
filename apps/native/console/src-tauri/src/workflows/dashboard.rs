//! The read-only dashboard overview, aggregated from module APIs.

use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_kernel::clock::{Clock, SystemClock};
use serde::Serialize;

use crate::commands::projects::with_projects;
use crate::error::CommandError;
use crate::state::AppState;

/// The numbers behind the dashboard cards and chart.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DashboardOverview {
    /// Projects with no wristbands, or with at least one not yet exported.
    pub active_projects: u32,
    /// Wristbands whose status is `in_progress`.
    pub wristbands_in_progress: u32,
    /// UIDs in use across all projects.
    pub codes_issued: u32,
    /// Sheets generated in the last 30 days.
    pub sheets_exported_last_30_days: u32,
    /// Generation totals per local day over the last 90 days (days without
    /// runs left out).
    pub exports_per_day: Vec<DailyExports>,
}

/// Export totals for one calendar day.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DailyExports {
    /// `YYYY-MM-DD`, local time.
    pub date: String,
    pub sheets: u32,
    /// Wristbands (rows) generated.
    pub wristbands: u32,
}

const DAY_MS: i64 = 86_400_000;

/// Builds the overview; days are local to `utc_offset_minutes` (east of
/// UTC, as the window reports it).
pub fn overview(
    state: &AppState,
    utc_offset_minutes: i32,
) -> Result<DashboardOverview, CommandError> {
    let projects = with_projects(state, |p| p.overview())?;
    let now = SystemClock.now_unix_ms();
    let (codes_issued, sheets, days) = {
        let conn = state.lock_db()?;
        let _ = conn.execute(
            "DELETE FROM export_runs
             WHERE NOT EXISTS (SELECT 1 FROM projects_projects p WHERE p.id = export_runs.project_id)
                OR NOT EXISTS (SELECT 1 FROM projects_wristbands w WHERE w.id = export_runs.wristband_id)",
            [],
        );
        let exports = Exports::new(&conn, &SystemClock);
        (
            Datasets::new(&conn, &SystemClock).issued_count()?,
            exports.sheets_since(now - 30 * DAY_MS)?,
            exports.per_day(now - 90 * DAY_MS, utc_offset_minutes)?,
        )
    };
    Ok(DashboardOverview {
        active_projects: projects.active_projects,
        wristbands_in_progress: projects.wristbands_in_progress,
        codes_issued,
        sheets_exported_last_30_days: sheets,
        exports_per_day: days
            .into_iter()
            .map(|d| DailyExports {
                date: d.date,
                sheets: d.sheets,
                wristbands: d.rows,
            })
            .collect(),
    })
}
