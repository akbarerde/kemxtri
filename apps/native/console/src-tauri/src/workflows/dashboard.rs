//! The read-only dashboard overview, aggregated from module APIs.

use kemxtri_dataset::Datasets;
use kemxtri_kernel::clock::SystemClock;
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
    /// Sheets exported in the last 30 days. Always 0 until the `export`
    /// module (M5).
    pub sheets_exported_last_30_days: u32,
    /// Export totals per day. Empty until the `export` module (M5).
    pub exports_per_day: Vec<DailyExports>,
}

/// Export totals for one calendar day.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct DailyExports {
    /// `YYYY-MM-DD`, local time.
    pub date: String,
    pub sheets: u32,
    pub wristbands: u32,
}

/// Builds the overview from the modules that exist so far.
pub fn overview(state: &AppState) -> Result<DashboardOverview, CommandError> {
    let projects = with_projects(state, |p| p.overview())?;
    let codes_issued = {
        let conn = state.lock_db()?;
        Datasets::new(&conn, &SystemClock).issued_count()?
    };
    Ok(DashboardOverview {
        active_projects: projects.active_projects,
        wristbands_in_progress: projects.wristbands_in_progress,
        codes_issued,
        sheets_exported_last_30_days: 0,
        exports_per_day: Vec::new(),
    })
}
