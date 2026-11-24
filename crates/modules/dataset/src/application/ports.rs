//! What the facade needs from storage.

use crate::domain::{NumberFormat, QrFormat};

/// Where a wristband's QR codes come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QrSource {
    Generated,
    Imported,
    Manual,
}

impl QrSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Generated => "generated",
            Self::Imported => "imported",
            Self::Manual => "manual",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "generated" => Some(Self::Generated),
            "imported" => Some(Self::Imported),
            "manual" => Some(Self::Manual),
            _ => None,
        }
    }
}

/// A `dataset_qr_setups` row: `format` is set exactly when the source is
/// `Generated`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QrSetup {
    pub(crate) project_id: String,
    pub(crate) source: QrSource,
    pub(crate) format: Option<QrFormat>,
}

/// Storage of formats, records, the issued-code registry and locks. Every
/// method works on one connection; `atomically` makes a group of calls
/// all-or-nothing (and nests inside an outer transaction).
pub(crate) trait DatasetRepository {
    fn atomically<T, E: From<String>>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<T, E>;

    fn qr_setup(&self, wristband_id: &str) -> Result<Option<QrSetup>, String>;
    fn save_qr_setup(&self, wristband_id: &str, setup: &QrSetup, now_ms: i64)
    -> Result<(), String>;
    fn number_format(&self, wristband_id: &str) -> Result<Option<NumberFormat>, String>;
    fn save_number_format(
        &self,
        wristband_id: &str,
        format: &NumberFormat,
        now_ms: i64,
    ) -> Result<(), String>;

    fn record_count(&self, wristband_id: &str) -> Result<u32, String>;
    /// `(no, qr_code)` for records `first..=last`, in order.
    fn records(
        &self,
        wristband_id: &str,
        first: u32,
        last: u32,
    ) -> Result<Vec<(u32, String)>, String>;
    /// Adds records numbered from `first_no` for `codes`, in order.
    fn insert_records(
        &self,
        wristband_id: &str,
        project_id: &str,
        first_no: u32,
        codes: &[String],
    ) -> Result<(), String>;
    /// Deletes records numbered `from_no` and up; returns their codes.
    fn delete_records_from(&self, wristband_id: &str, from_no: u32) -> Result<Vec<String>, String>;

    /// Whether `code` was ever issued, to any wristband, in any status.
    fn ever_issued(&self, code: &str) -> Result<bool, String>;
    /// Whether a wristband of `project_id` other than `except` has a record
    /// with `code` (`except` None: any wristband of the project).
    fn used_in_project(
        &self,
        project_id: &str,
        except: Option<&str>,
        code: &str,
    ) -> Result<bool, String>;
    /// Whether an active registry entry of another project has `code`.
    fn used_in_other_projects(&self, project_id: &str, code: &str) -> Result<bool, String>;
    /// Records `codes` as active for the wristband (re-activating retired
    /// entries of the same wristband).
    fn issue(
        &self,
        codes: &[String],
        wristband_id: &str,
        project_id: &str,
        source: QrSource,
        now_ms: i64,
    ) -> Result<(), String>;
    /// Marks the wristband's entries for `codes` retired.
    fn retire(&self, wristband_id: &str, codes: &[String], now_ms: i64) -> Result<(), String>;
    /// Marks every active entry of the wristband retired.
    fn retire_all(&self, wristband_id: &str, now_ms: i64) -> Result<(), String>;
    fn active_count(&self) -> Result<u32, String>;

    fn locked_at(&self, wristband_id: &str) -> Result<Option<i64>, String>;
    /// Locks (`Some`) or unlocks (`None`) and logs the action.
    fn set_lock(&self, wristband_id: &str, at_ms: Option<i64>, now_ms: i64) -> Result<(), String>;

    /// Deletes the setup, the number format, the records and the lock.
    fn forget(&self, wristband_id: &str) -> Result<(), String>;
}
