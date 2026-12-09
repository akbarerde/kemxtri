//! Data shapes that cross the IPC boundary (no `i64`/`u64`: specta would
//! export them as `bigint`).

use serde::{Deserialize, Serialize};
use specta::Type;

/// What a column holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ColumnKindDto {
    /// `prefix-` (when the prefix is not empty) and `length` random
    /// hexadecimal characters, unique on this PC.
    Uid { prefix: String, length: u32 },
    /// `prefix-` (when not empty) and a number from `start`, zero-padded to
    /// `digits`.
    Sequential {
        prefix: String,
        digits: u32,
        start: u32,
    },
    /// The same text on every row.
    Static { value: String },
    /// Cells from an imported file.
    Imported,
}

/// A column to create.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInput {
    pub name: String,
    pub kind: ColumnKindDto,
}

/// The columns at dialog open and each submitted column's original index.
#[derive(Debug, Clone, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EditColumnsInput {
    pub before: Vec<ColumnInput>,
    pub positions: Vec<Option<u32>>,
}

/// A stored column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ColumnDto {
    pub name: String,
    pub kind: ColumnKindDto,
}

/// Where a wristband's data came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DataSourceDto {
    Imported,
    Created,
}

/// A wristband's data: its columns, row count and lock state.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DataDto {
    pub wristband_id: String,
    /// `None` until data is imported or created.
    pub source: Option<DataSourceDto>,
    /// The imported file's name (without folders).
    pub file_name: Option<String>,
    pub columns: Vec<ColumnDto>,
    pub row_count: u32,
    /// Locked after export: data and print settings can't change.
    pub locked: bool,
    pub locked_at_ms: Option<f64>,
}

/// One row: its number (from 1) and a cell per column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RowDto {
    pub no: u32,
    pub cells: Vec<String>,
}

/// A page of rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RowsPageDto {
    /// Every row of the wristband.
    pub total: u32,
    pub rows: Vec<RowDto>,
}

/// What adding a file's rows would do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppendCheckDto {
    /// Rows the file adds.
    pub row_count: u32,
    /// Of those, rows identical to a row already in the data.
    pub duplicate_count: u32,
}

/// A data file as the import dialog shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TablePreviewDto {
    /// Names from the header row when `has_header`, otherwise "Column A",
    /// "Column B", …
    pub columns: Vec<String>,
    /// The column names when the first row is not a header ("Column A", …).
    pub plain_columns: Vec<String>,
    /// The first row's cells (the header names when it is one).
    pub first_row: Vec<String>,
    /// Up to 3 rows below the first one.
    pub samples: Vec<Vec<String>>,
    /// Rows including the first one.
    pub row_count: u32,
    /// Whether the first row looks like a header.
    pub has_header: bool,
}

/// Where an issued UID came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CodeSourceDto {
    Generated,
    Imported,
    Manual,
}

/// Whether an issued UID is still on a wristband's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CodeStatusDto {
    Active,
    /// Removed from the data; never issued again.
    Retired,
}

/// A UID in the registry of codes issued on this PC.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IssuedCodeDto {
    pub code: String,
    pub wristband_id: String,
    pub project_id: String,
    pub source: CodeSourceDto,
    pub status: CodeStatusDto,
    pub issued_at_ms: f64,
    pub retired_at_ms: Option<f64>,
    /// The code's row in its wristband's data, while active.
    pub row: Option<u32>,
}

/// Registry codes found by a search.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeSearch {
    pub matches: Vec<IssuedCodeDto>,
    /// More codes matched than were returned.
    pub more: bool,
}

/// How many UIDs the registry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CodeTotalsDto {
    pub active: u32,
    pub retired: u32,
}
