//! What the use cases need from storage.

use crate::domain::Column;

/// Where a wristband's data came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Imported,
    Created,
}

impl Source {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Imported => "imported",
            Self::Created => "created",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "imported" => Some(Self::Imported),
            "created" => Some(Self::Created),
            _ => None,
        }
    }
}

/// A `dataset_sources` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceRow {
    pub(crate) project_id: String,
    pub(crate) kind: Source,
    pub(crate) file_name: Option<String>,
    pub(crate) row_count: u32,
}

/// Storage of data sources, columns, rows, the issued-code registry and
/// locks. Every method works on one connection; `atomically` makes a group
/// of calls all-or-nothing (and nests inside an outer transaction).
pub(crate) trait DatasetRepository {
    fn atomically<T, E: From<String>>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<T, E>;

    fn source(&self, wristband_id: &str) -> Result<Option<SourceRow>, String>;
    fn columns(&self, wristband_id: &str) -> Result<Vec<Column>, String>;
    /// `(no, cells)` for rows `first..=last`, in order.
    fn rows(
        &self,
        wristband_id: &str,
        first: u32,
        last: u32,
    ) -> Result<Vec<(u32, Vec<String>)>, String>;

    /// Deletes the wristband's source, columns and rows, then stores the
    /// new source and columns (rows are added with `insert_rows`).
    fn replace(
        &self,
        wristband_id: &str,
        source: &SourceRow,
        columns: &[Column],
        now_ms: i64,
    ) -> Result<(), String>;
    fn set_row_count(&self, wristband_id: &str, rows: u32, now_ms: i64) -> Result<(), String>;
    /// Adds rows numbered from `first_no`, in order.
    fn insert_rows(
        &self,
        wristband_id: &str,
        first_no: u32,
        rows: &[Vec<String>],
    ) -> Result<(), String>;
    /// Deletes rows numbered `from_no` and up; returns their cells.
    fn delete_rows_from(
        &self,
        wristband_id: &str,
        from_no: u32,
    ) -> Result<Vec<Vec<String>>, String>;

    /// Whether `code` was ever issued, to any wristband, in any status.
    fn ever_issued(&self, code: &str) -> Result<bool, String>;
    /// Records generated `codes` as active for the wristband.
    fn issue(
        &self,
        codes: &[String],
        wristband_id: &str,
        project_id: &str,
        now_ms: i64,
    ) -> Result<(), String>;
    /// Marks the wristband's entries for `codes` retired.
    fn retire(&self, wristband_id: &str, codes: &[String], now_ms: i64) -> Result<(), String>;
    /// Marks every active entry of the wristband retired.
    fn retire_all(&self, wristband_id: &str, now_ms: i64) -> Result<(), String>;
    fn active_codes(&self, wristband_id: &str) -> Result<Vec<String>, String>;
    fn active_count(&self) -> Result<u32, String>;
    /// Registry codes containing `needle`: an exact match first, then
    /// active before retired, then by code; at most `limit`.
    fn search_codes(&self, needle: &str, limit: u32) -> Result<Vec<IssuedCodeRow>, String>;
    /// The first row of the wristband's data holding `code` in a cell.
    fn code_row(&self, wristband_id: &str, code: &str) -> Result<Option<u32>, String>;
    /// Active and retired codes in the registry.
    fn code_counts(&self) -> Result<(u32, u32), String>;
    /// Distinct active codes of `wristband_ids` also issued, in any status,
    /// to a wristband outside the list.
    fn issued_elsewhere(&self, wristband_ids: &[String]) -> Result<u32, String>;

    fn locked_at(&self, wristband_id: &str) -> Result<Option<i64>, String>;
    fn is_export_locked(&self, wristband_id: &str) -> Result<bool, String>;
    /// Locks (`Some(exported)`) or unlocks (`None`) and logs the action.
    fn set_lock(&self, wristband_id: &str, lock: Option<bool>, now_ms: i64) -> Result<(), String>;

    /// Deletes the source, the columns, the rows and the lock.
    fn forget(&self, wristband_id: &str) -> Result<(), String>;
}

/// A `dataset_issued_codes` row.
pub(crate) struct IssuedCodeRow {
    pub(crate) code: String,
    pub(crate) wristband_id: String,
    pub(crate) project_id: String,
    /// "generated", "imported" or "manual".
    pub(crate) source: String,
    /// "active" or "retired".
    pub(crate) status: String,
    pub(crate) issued_at_ms: i64,
    pub(crate) retired_at_ms: Option<i64>,
}
