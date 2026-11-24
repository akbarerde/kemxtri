//! Data shapes that cross the IPC boundary (no `i64`/`u64`: specta would
//! export them as `bigint`).

use serde::{Deserialize, Serialize};
use specta::Type;

/// The symbols the random part of a QR code is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum QrCharsetDto {
    Hex,
    Digits,
    Alphanumeric,
}

/// Where a wristband's QR codes come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum QrSourceDto {
    Generated,
    Imported,
    Manual,
}

/// The format of generated QR codes: `prefix` plus `length` random symbols.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct QrFormatDto {
    pub prefix: String,
    pub charset: QrCharsetDto,
    pub length: u32,
}

/// The format of sequential numbers: `prefix` plus a zero-padded number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NumberFormatDto {
    pub prefix: String,
    pub digits: u32,
    pub start: u32,
}

/// A wristband's data settings and state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DatasetDto {
    pub wristband_id: String,
    /// `None` until codes are generated, imported or typed in.
    pub qr_source: Option<QrSourceDto>,
    /// The stored format of generated codes, or the default one.
    pub qr_format: QrFormatDto,
    /// How many records have a QR code.
    pub qr_count: u32,
    /// The stored number format, or the default one.
    pub number_format: NumberFormatDto,
    /// Locked after export: codes and print settings can't change.
    pub locked: bool,
    pub locked_at_ms: Option<f64>,
}

/// One record of the code list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordRowDto {
    pub no: u32,
    /// `None` when the number add-on is off.
    pub number: Option<String>,
    /// `None` when the QR add-on is off or the record has no code yet.
    pub qr_code: Option<String>,
}

/// A page of the code list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordsPageDto {
    /// The wristband's quantity.
    pub total: u32,
    pub rows: Vec<RecordRowDto>,
}

/// Rows of an import that share one problem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RowProblemDto {
    /// Shown after the row numbers, for example "repeats row 3".
    pub reason: String,
    /// The first 10 row numbers.
    pub rows: Vec<u32>,
    /// How many more rows have this problem.
    pub more: u32,
}

/// The result of checking codes before they are stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CodeCheckDto {
    /// Codes that can be stored (when there are no problems).
    pub code_count: u32,
    /// Empty cells, which are skipped.
    pub skipped_empty: u32,
    pub problems: Vec<RowProblemDto>,
    /// Usable codes that another project also has: a warning only.
    pub other_project_count: u32,
}

/// Which add-ons the wristband prints (from its settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddOnsInput {
    pub qr_code: bool,
    pub sequential_number: bool,
}
