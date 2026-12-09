//! Reading the cells of a CSV or spreadsheet file.

use std::path::Path;

use calamine::{Data, Reader, open_workbook_auto};

/// The largest file read (20 MB).
pub(crate) const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// Why a file can't be read as a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadError {
    Extension,
    TooLarge,
    NotUtf8,
    Unreadable,
    TooManyRows,
    TooManyColumns,
}

/// A file's rows as `(file row number, cells)`, 1-based and in order.
/// Cell indexes are the file's own columns (0 = A). Trailing empty rows
/// are dropped.
pub(crate) type Rows = Vec<(u32, Vec<String>)>;

/// Reads the rows of a `.csv`/`.txt` file (UTF-8) or of the first sheet of
/// a `.xlsx`/`.xls`/`.ods` workbook.
pub(crate) fn read_rows(path: &Path) -> Result<Rows, ReadError> {
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let spreadsheet = match extension.as_str() {
        "csv" | "txt" => false,
        "xlsx" | "xls" | "ods" => true,
        _ => return Err(ReadError::Extension),
    };
    let size = std::fs::metadata(path)
        .map_err(|_| ReadError::Unreadable)?
        .len();
    if size > MAX_BYTES {
        return Err(ReadError::TooLarge);
    }
    let mut rows = if spreadsheet {
        read_spreadsheet(path)?
    } else {
        read_csv(path)?
    };
    while rows
        .last()
        .is_some_and(|(_, cells)| cells.iter().all(|c| c.trim().is_empty()))
    {
        rows.pop();
    }
    Ok(rows)
}

fn read_csv(path: &Path) -> Result<Rows, ReadError> {
    let bytes = std::fs::read(path).map_err(|_| ReadError::Unreadable)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| ReadError::NotUtf8)?;
    let first_line = text.lines().next().unwrap_or("");
    // The delimiter is whichever of , ; and tab the first line has most of.
    let delimiter = b",;\t"
        .iter()
        .copied()
        .max_by_key(|d| {
            (
                first_line.bytes().filter(|b| b == d).count(),
                // Ties go to the comma.
                usize::from(*d == b','),
            )
        })
        .unwrap_or(b',');
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    // A record's row number is the line it starts on, counted from its
    // byte offset (blank lines and quoted line breaks stay counted).
    let line_starts: Vec<usize> = text
        .bytes()
        .enumerate()
        .filter(|&(_, b)| b == b'\n')
        .map(|(i, _)| i)
        .collect();
    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|_| ReadError::Unreadable)?;
        let byte = record.position().map_or(0, |p| p.byte()) as usize;
        // After a CRLF, the next record's position is its line feed.
        let line = line_starts.partition_point(|&newline| newline <= byte) + 1;
        rows.push((line as u32, record.iter().map(str::to_owned).collect()));
    }
    Ok(rows)
}

fn read_spreadsheet(path: &Path) -> Result<Rows, ReadError> {
    let mut workbook = open_workbook_auto(path).map_err(|_| ReadError::Unreadable)?;
    let Some(range) = workbook.worksheet_range_at(0) else {
        return Ok(Vec::new());
    };
    let range = range.map_err(|_| ReadError::Unreadable)?;
    let Some((first_row, first_column)) = range.start() else {
        return Ok(Vec::new());
    };
    // Refuse absurd dimensions before converting the range cell by cell:
    // the import caps are 100,000 rows and 50 kept columns, so a sheet
    // claiming far more rows, or a width no kept-column filter could
    // justify, is not a real data file.
    let Some((last_row, last_column)) = range.end() else {
        return Ok(Vec::new());
    };
    let height = u64::from(last_row) + 1 - u64::from(first_row);
    let width = u64::from(last_column) + 1 - u64::from(first_column);
    if height > 100_001 {
        return Err(ReadError::TooManyRows);
    }
    if width > 50_000 {
        return Err(ReadError::TooManyColumns);
    }
    Ok(range
        .rows()
        .enumerate()
        .map(|(i, cells)| {
            let mut row = vec![String::new(); first_column as usize];
            row.extend(cells.iter().map(cell_text));
            (first_row + i as u32 + 1, row)
        })
        .collect())
}

/// A cell as the text an operator sees: whole numbers without `.0`.
fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(text) => text.clone(),
        Data::Int(value) => value.to_string(),
        Data::Float(value) if value.fract() == 0.0 && value.abs() < 1e15 => {
            format!("{}", *value as i64)
        }
        Data::Bool(value) => if *value { "TRUE" } else { "FALSE" }.to_owned(),
        other => other.to_string(),
    }
}
