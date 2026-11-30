//! The ERP dashboard: figures from the studio directory.

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_sales::local_date;
use kemxtri_studio_directory::StudioDirectory;
use serde::Serialize;

/// The numbers behind the dashboard cards and chart.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DashboardOverview {
    /// Projects with at least one wristband not yet exported.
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
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct DailyExports {
    /// `YYYY-MM-DD`, local time.
    pub date: String,
    pub sheets: u32,
    /// Wristbands (rows) generated.
    pub wristbands: u32,
}

const DAY_MS: i64 = 86_400_000;

/// Builds the overview; days are local to `utc_offset_minutes` (east of UTC,
/// as the window reports it).
pub fn overview(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    utc_offset_minutes: i32,
) -> Result<DashboardOverview, CommandError> {
    let directory = StudioDirectory::new(tx, audit);
    let (active_projects, wristbands_in_progress, codes_issued) = directory.overview_counts()?;
    let now = clock.now_unix_ms();
    let sheets_exported_last_30_days = directory
        .export_runs_since(now - 30 * DAY_MS)?
        .iter()
        .map(|run| run.sheets())
        .sum();
    let mut days: Vec<DailyExports> = Vec::new();
    for run in directory.export_runs_since(now - 90 * DAY_MS)? {
        let date = local_date(run.generated_at_ms, utc_offset_minutes)?;
        match days.iter_mut().find(|day| day.date == date) {
            Some(day) => {
                day.sheets += run.sheets();
                day.wristbands += run.rows();
            }
            None => days.push(DailyExports {
                date,
                sheets: run.sheets(),
                wristbands: run.rows(),
            }),
        }
    }
    days.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(DashboardOverview {
        active_projects,
        wristbands_in_progress,
        codes_issued,
        sheets_exported_last_30_days,
        exports_per_day: days,
    })
}
