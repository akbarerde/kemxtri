//! Data shapes that cross the IPC boundary.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Which rows a run printed: all of them, the ones added since, or printed
/// sheets again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScopeDto {
    All,
    NewRows,
    Reprint,
}

/// The rows a printed sheet holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintedSheet {
    /// Its "PAGE." number.
    pub sheet: u32,
    pub first_row: u32,
    pub last_row: u32,
}

/// A run to record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunInput {
    pub wristband_id: String,
    pub project_id: String,
    pub scope: ScopeDto,
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
    pub last_sheet: u32,
}

/// A recorded run.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunDto {
    pub id: String,
    pub wristband_id: String,
    pub project_id: String,
    pub scope: ScopeDto,
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
    pub last_sheet: u32,
    pub generated_at_ms: f64,
}

/// Sheets and rows generated on one local calendar day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayTotals {
    /// `YYYY-MM-DD`.
    pub date: String,
    pub sheets: u32,
    pub rows: u32,
}
