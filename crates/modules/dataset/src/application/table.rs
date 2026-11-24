//! Picking the code column of a CSV or spreadsheet file.

use std::path::Path;

use serde::{Deserialize, Serialize};
use specta::Type;

use super::error::DatasetsError;
use crate::domain::{QR_TEXT_MAX, is_code_text};
use crate::infrastructure::table_file::{ReadError, Rows, read_rows};

/// The most rows (codes) a file may have, after its header.
const MAX_ROWS: usize = 100_000;
/// Sample values shown per column.
const SAMPLES: usize = 5;

/// One column of a code file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ColumnDto {
    /// The file's column index (0 = A).
    pub index: u32,
    /// The header cell, or "Column A", "Column B", … without a header.
    pub header: String,
    /// The first non-empty values below the header, at most 5.
    pub samples: Vec<String>,
}

/// The columns of a code file, for choosing the one with the codes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TableDto {
    pub columns: Vec<ColumnDto>,
    /// Rows below the header.
    pub row_count: u32,
    /// Whether the first row looks like a header: every cell filled, and a
    /// column whose first cell can't be a code ("Ticket ID") while a cell
    /// below it is one.
    pub has_header: bool,
}

/// The columns of the file at `path`.
pub fn read_table(path: &Path) -> Result<TableDto, DatasetsError> {
    let rows = load(path)?;
    let Some((_, first)) = rows.first() else {
        return Err(DatasetsError::invalid("file", "This file is empty."));
    };
    // A header: every first-row cell filled, and some column whose first
    // cell can't be a code while a cell below it is one ("Ticket ID" over
    // "VVIP-0001").
    let has_header = !first.is_empty()
        && first.iter().all(|cell| !cell.trim().is_empty())
        && first.iter().enumerate().any(|(index, cell)| {
            !is_code(cell)
                && rows[1..]
                    .iter()
                    .filter_map(|(_, cells)| cells.get(index))
                    .any(|below| is_code(below))
        });
    let data = &rows[usize::from(has_header)..];
    if data.len() > MAX_ROWS {
        return Err(DatasetsError::invalid(
            "file",
            "A file can hold at most 100,000 codes.",
        ));
    }
    let width = rows.iter().map(|(_, cells)| cells.len()).max().unwrap_or(0);
    let columns = (0..width)
        .map(|index| {
            let header = has_header
                .then(|| first.get(index).map(|c| c.trim().to_owned()))
                .flatten()
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| format!("Column {}", column_letter(index)));
            let samples = data
                .iter()
                .filter_map(|(_, cells)| cells.get(index))
                .map(|cell| cell.trim())
                .filter(|cell| !cell.is_empty())
                .take(SAMPLES)
                .map(str::to_owned)
                .collect();
            ColumnDto {
                index: index as u32,
                header,
                samples,
            }
        })
        .collect();
    Ok(TableDto {
        columns,
        row_count: data.len() as u32,
        has_header,
    })
}

/// The cells of `column` as `(file row number, cell)`, below the header
/// row when `has_header` is set. Missing cells are empty.
pub fn column_rows(
    path: &Path,
    column: u32,
    has_header: bool,
) -> Result<Vec<(u32, String)>, DatasetsError> {
    let rows = load(path)?;
    Ok(rows
        .into_iter()
        .skip(usize::from(has_header))
        .map(|(row, cells)| (row, cells.get(column as usize).cloned().unwrap_or_default()))
        .collect())
}

fn load(path: &Path) -> Result<Rows, DatasetsError> {
    let rows = read_rows(path).map_err(|error| {
        DatasetsError::invalid(
            "file",
            match error {
                ReadError::Extension => "Choose a .csv, .txt, .xlsx, .xls or .ods file.",
                ReadError::TooLarge => "Files can be at most 20 MB.",
                ReadError::NotUtf8 => "Save the file as UTF-8 CSV, or as an Excel workbook.",
                ReadError::Unreadable => "This file can't be read.",
            },
        )
    })?;
    // One extra row is allowed for a header.
    if rows.len() > MAX_ROWS + 1 {
        return Err(DatasetsError::invalid(
            "file",
            "A file can hold at most 100,000 codes.",
        ));
    }
    Ok(rows)
}

/// Whether a cell could be a QR code.
fn is_code(cell: &str) -> bool {
    let cell = cell.trim();
    !cell.is_empty() && is_code_text(cell) && cell.chars().count() <= QR_TEXT_MAX
}

/// Excel's column name: 0 → A, 25 → Z, 26 → AA.
fn column_letter(index: usize) -> String {
    let mut n = index + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push(char::from(b'A' + rem as u8));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}
