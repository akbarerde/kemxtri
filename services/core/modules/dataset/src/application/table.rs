//! Reading a CSV or spreadsheet file as a data table.

use kemxtri_kernel::message::Message;
use std::path::Path;

use super::dto::TablePreviewDto;
use super::error::DatasetsError;
use super::facade::{MAX_IMPORTED_COLUMNS, MAX_ROWS};
use crate::domain::column::{column_letters, imported_names};
use crate::infrastructure::table_file::{ReadError, read_rows};

/// Rows shown below the first one in the preview.
const SAMPLES: usize = 3;

/// The file at `path` as the import dialog shows it.
pub fn read_table(path: &Path) -> Result<TablePreviewDto, DatasetsError> {
    let rows = load(path)?;
    let width = rows[0].len();
    let first = rows[0].clone();
    let has_header = looks_like_header(&rows);
    Ok(TablePreviewDto {
        columns: if has_header {
            imported_names(&first)
        } else {
            plain_names(width)
        },
        plain_columns: plain_names(width),
        first_row: first,
        samples: rows.iter().skip(1).take(SAMPLES).cloned().collect(),
        row_count: rows.len() as u32,
        has_header,
    })
}

/// The file's header (empty names when `has_header` is false) and data
/// rows, each padded to the same width.
pub fn table_data(
    path: &Path,
    has_header: bool,
) -> Result<(Vec<String>, Vec<Vec<String>>), DatasetsError> {
    let mut rows = load(path)?;
    let header = if has_header {
        rows.remove(0)
    } else {
        vec![String::new(); rows[0].len()]
    };
    if rows.is_empty() {
        return Err(DatasetsError::invalid(
            "file",
            Message::new("error.data.empty"),
        ));
    }
    Ok((header, rows))
}

/// The file's rows with columns that are empty throughout removed, every
/// row padded to the same width, and the size limits checked.
fn load(path: &Path) -> Result<Vec<Vec<String>>, DatasetsError> {
    let rows: Vec<Vec<String>> = read_rows(path)
        .map_err(|error| {
            DatasetsError::invalid(
                "file",
                match error {
                    ReadError::Extension => Message::new("error.data.extension"),
                    ReadError::TooLarge => Message::new("error.data.fileTooLarge"),
                    ReadError::NotUtf8 => Message::new("error.data.notUtf8"),
                    ReadError::Unreadable => Message::new("error.data.unreadable"),
                    ReadError::TooManyRows => Message::new("error.data.fileRows"),
                    ReadError::TooManyColumns => Message::new("error.data.fileColumns"),
                },
            )
        })?
        .into_iter()
        .map(|(_, cells)| cells)
        .collect();
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let kept: Vec<usize> = (0..width)
        .filter(|&i| {
            rows.iter()
                .any(|cells| cells.get(i).is_some_and(|c| !c.trim().is_empty()))
        })
        .collect();
    if rows.is_empty() || kept.is_empty() {
        return Err(DatasetsError::invalid(
            "file",
            Message::new("error.data.empty"),
        ));
    }
    // One extra row may be the header.
    if rows.len() > MAX_ROWS + 1 {
        return Err(DatasetsError::invalid(
            "file",
            Message::new("error.data.fileRows"),
        ));
    }
    if kept.len() > MAX_IMPORTED_COLUMNS {
        return Err(DatasetsError::invalid(
            "file",
            Message::new("error.data.fileColumns"),
        ));
    }
    Ok(rows
        .into_iter()
        .map(|cells| {
            kept.iter()
                .map(|&i| {
                    cells
                        .get(i)
                        .map(|c| c.trim().to_owned())
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect())
}

fn plain_names(width: usize) -> Vec<String> {
    (0..width)
        .map(|i| format!("Column {}", column_letters(i)))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Empty,
    /// Digits with optional sign and separators: "12", "1.500", "-3".
    Number,
    /// Upper-case letters and digits with dashes, at least one digit:
    /// "VVIP-0001", "A12".
    Code,
    Text,
}

fn shape(cell: &str) -> Shape {
    let cell = cell.trim();
    if cell.is_empty() {
        return Shape::Empty;
    }
    let digits = cell.chars().filter(char::is_ascii_digit).count();
    let number = digits > 0
        && cell.chars().enumerate().all(|(i, c)| {
            c.is_ascii_digit() || matches!(c, '.' | ',') || (i == 0 && matches!(c, '-' | '+'))
        });
    if number {
        return Shape::Number;
    }
    let code = digits > 0
        && cell
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '/'));
    if code { Shape::Code } else { Shape::Text }
}

/// A header: at least one row below it, every cell filled, no repeated or
/// number-like names, and a column whose first cell is text while most
/// cells below it are numbers or codes ("Ticket ID" over "VVIP-0001").
fn looks_like_header(rows: &[Vec<String>]) -> bool {
    let first = &rows[0];
    if rows.len() < 2 || first.iter().any(|c| c.trim().is_empty()) {
        return false;
    }
    let mut names: Vec<String> = first.iter().map(|c| c.trim().to_lowercase()).collect();
    names.sort();
    names.dedup();
    if names.len() != first.len() || first.iter().any(|c| shape(c) == Shape::Number) {
        return false;
    }
    (0..first.len()).any(|i| {
        if shape(&first[i]) != Shape::Text {
            return false;
        }
        let below: Vec<Shape> = rows[1..]
            .iter()
            .take(50)
            .map(|cells| shape(cells.get(i).map_or("", String::as_str)))
            .filter(|s| *s != Shape::Empty)
            .collect();
        let coded = below
            .iter()
            .filter(|s| matches!(s, Shape::Number | Shape::Code))
            .count();
        !below.is_empty() && coded * 2 > below.len()
    })
}
