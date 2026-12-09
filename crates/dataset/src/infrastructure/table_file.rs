//! Reading the cells of a CSV or spreadsheet file.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use calamine::{Data, Reader, open_workbook_auto};
use quick_xml::events::{BytesStart, Event};
use zip::ZipArchive;

/// The largest file read (20 MB).
pub(crate) const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// Sheet limits, matching the import caps downstream. Calamine densifies a
/// sheet's bounding box into one cell vector before any of this is checked
/// here, so spreadsheets are also pre-scanned (below) and the bounding box
/// area is capped: two cells at opposite corners must not allocate first
/// and be refused second.
const MAX_HEIGHT: u64 = 100_001;
const MAX_WIDTH: u64 = 50_000;
/// Bounding-box cells. A dense 100,001 x 50 sheet (the largest import the
/// caps allow) is about 5.1M cells; beyond that the sheet cannot become a
/// table here anyway.
const MAX_RANGE_CELLS: u64 = 5_100_000;
/// Most sheet XML the pre-scan will stream through (256 MB). The dense
/// import above is roughly 200 MB of XML; a zip entry inflating past this
/// is not a data file.
const MAX_PRESCAN_BYTES: u64 = 256 * 1024 * 1024;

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
        prescan(path, &extension)?;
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
    // justify, is not a real data file. The pre-scan applies the same
    // limits before calamine densifies; this pass also covers `.xls`,
    // whose binary grid (65,536 x 256) bounds the allocation by itself.
    let Some((last_row, last_column)) = range.end() else {
        return Ok(Vec::new());
    };
    let height = u64::from(last_row) + 1 - u64::from(first_row);
    let width = u64::from(last_column) + 1 - u64::from(first_column);
    check_dimensions(height, width)?;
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

/// The sheet limits applied to a bounding box of `height` by `width`.
fn check_dimensions(height: u64, width: u64) -> Result<(), ReadError> {
    if height > MAX_HEIGHT {
        return Err(ReadError::TooManyRows);
    }
    if width > MAX_WIDTH {
        return Err(ReadError::TooManyColumns);
    }
    if height.saturating_mul(width) > MAX_RANGE_CELLS {
        return Err(if width > height {
            ReadError::TooManyColumns
        } else {
            ReadError::TooManyRows
        });
    }
    Ok(())
}

/// The smallest box covering every valued cell seen so far (1-based).
#[derive(Clone, Copy, Default)]
struct Bounds {
    min_row: Option<u64>,
    max_row: u64,
    min_col: Option<u64>,
    max_col: u64,
}

impl Bounds {
    fn add(&mut self, row: u64, col: u64) -> Result<(), ReadError> {
        self.min_row = Some(self.min_row.map_or(row, |min| min.min(row)));
        self.min_col = Some(self.min_col.map_or(col, |min| min.min(col)));
        self.max_row = self.max_row.max(row);
        self.max_col = self.max_col.max(col);
        self.check()
    }

    fn check(self) -> Result<(), ReadError> {
        let Some(min_row) = self.min_row else {
            return Ok(());
        };
        // min_col is always set with min_row.
        let min_col = self.min_col.unwrap_or(1);
        check_dimensions(self.max_row + 1 - min_row, self.max_col + 1 - min_col)
    }
}

/// Bounds the first sheet of an `.xlsx`/`.ods` workbook by streaming its
/// sheet XML, before calamine materializes the whole bounding box.
/// `.xls` has no XML to stream; its fixed 65,536 x 256 grid is the bound.
fn prescan(path: &Path, extension: &str) -> Result<(), ReadError> {
    match extension {
        "xlsx" => prescan_xlsx(path),
        "ods" => prescan_ods(path),
        _ => Ok(()),
    }
}

fn open_archive(path: &Path) -> Result<Option<ZipArchive<File>>, ReadError> {
    let file = File::open(path).map_err(|_| ReadError::Unreadable)?;
    // Not a zip at all: leave the unreadable verdict to calamine.
    Ok(ZipArchive::new(file).ok())
}

fn prescan_xlsx(path: &Path) -> Result<(), ReadError> {
    let Some(mut archive) = open_archive(path)? else {
        return Ok(());
    };
    let entries = match first_sheet_entry(&mut archive) {
        Some(name) if archive.by_name(&name).is_ok() => vec![name],
        _ => archive
            .file_names()
            .filter_map(Result::ok)
            .filter(|name| name.starts_with("xl/worksheets/") && name.ends_with(".xml"))
            .map(|name| name.into_owned())
            .collect(),
    };
    for name in &entries {
        let entry = archive.by_name(name).map_err(|_| ReadError::Unreadable)?;
        scan_xlsx_sheet(entry)?;
    }
    Ok(())
}

/// The zip path of the workbook's first sheet, via workbook.xml and its
/// relationship file. `None` when either does not resolve.
fn first_sheet_entry(archive: &mut ZipArchive<File>) -> Option<String> {
    let id = relationship_id(archive.by_name("xl/workbook.xml").ok()?)?;
    let target = relationship_target(archive.by_name("xl/_rels/workbook.xml.rels").ok()?, &id)?;
    let target = target.trim().trim_start_matches('/');
    let target = target.strip_prefix("./").unwrap_or(target);
    if target.is_empty() || target.split('/').any(|part| part == "..") {
        return None;
    }
    Some(if target.starts_with("xl/") {
        target.to_owned()
    } else {
        format!("xl/{target}")
    })
}

fn relationship_id<R: Read>(reader: R) -> Option<String> {
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(reader));
    let mut buf = Vec::new();
    loop {
        match xml.read_event_into(&mut buf) {
            Ok(Event::Start(event)) if local_name(event.name().as_ref().as_bytes()) == b"sheet" => {
                return attribute(&event, b"id").filter(|value| !value.is_empty());
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
        buf.clear();
    }
}

fn relationship_target<R: Read>(reader: R, id: &str) -> Option<String> {
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(reader));
    let mut buf = Vec::new();
    loop {
        match xml.read_event_into(&mut buf) {
            Ok(Event::Start(event) | Event::Empty(event))
                if local_name(event.name().as_ref().as_bytes()) == b"Relationship" =>
            {
                let matches = attribute(&event, b"Id").is_some_and(|value| value == id);
                if matches {
                    return attribute(&event, b"Target");
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
        buf.clear();
    }
}

/// Streams one xlsx worksheet, recording the box over cells that carry a
/// value (`<v>`, `<f>` or `<is>` child), aborting as soon as the box
/// breaks the sheet limits.
fn scan_xlsx_sheet<R: Read>(reader: R) -> Result<(), ReadError> {
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(reader));
    let mut buf = Vec::new();
    let mut scanned = 0u64;
    let mut bounds = Bounds::default();
    let mut pending: Option<(u64, u64)> = None;
    loop {
        let event = match xml.read_event_into(&mut buf) {
            Ok(event) => event,
            Err(_) => {
                return Err(if scanned > MAX_PRESCAN_BYTES {
                    ReadError::TooLarge
                } else {
                    ReadError::Unreadable
                });
            }
        };
        scanned = xml.buffer_position();
        if scanned > MAX_PRESCAN_BYTES {
            return Err(ReadError::TooLarge);
        }
        match &event {
            Event::Start(event) => match local_name(event.name().as_ref().as_bytes()) {
                b"c" => {
                    pending = attribute(event, b"r").and_then(|value| parse_cell_ref(&value));
                }
                b"v" | b"f" | b"is" => {
                    if let Some((row, col)) = pending.take() {
                        bounds.add(row, col)?;
                    }
                }
                _ => {}
            },
            Event::End(event) if local_name(event.name().as_ref().as_bytes()) == b"c" => {
                pending = None;
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    bounds.check()
}

/// Bounds the first table of an `.ods` workbook by streaming content.xml.
/// Only valued cells extend the box, so trailing repeated empty rows and
/// columns (which writers emit freely) do not count against the limits,
/// while a repeated valued row or column does, repeats included.
fn prescan_ods(path: &Path) -> Result<(), ReadError> {
    let Some(mut archive) = open_archive(path)? else {
        return Ok(());
    };
    let Ok(entry) = archive.by_name("content.xml") else {
        return Ok(());
    };
    scan_ods_content(entry)
}

fn scan_ods_content<R: Read>(reader: R) -> Result<(), ReadError> {
    let mut xml = quick_xml::Reader::from_reader(BufReader::new(reader));
    let mut buf = Vec::new();
    let mut scanned = 0u64;
    let mut bounds = Bounds::default();
    let mut table_depth = 0u32;
    let mut next_row = 1u64;
    let mut row_start = 1u64;
    let mut next_col = 1u64;
    let mut cell_start_col = 1u64;
    let mut cell_end_col = 0u64;
    let mut cell_valued = false;
    loop {
        let event = match xml.read_event_into(&mut buf) {
            Ok(event) => event,
            Err(_) => {
                return Err(if scanned > MAX_PRESCAN_BYTES {
                    ReadError::TooLarge
                } else {
                    ReadError::Unreadable
                });
            }
        };
        scanned = xml.buffer_position();
        if scanned > MAX_PRESCAN_BYTES {
            return Err(ReadError::TooLarge);
        }
        match &event {
            Event::Start(event) => match local_name(event.name().as_ref().as_bytes()) {
                b"table" => table_depth += 1,
                b"table-row" if table_depth == 1 => {
                    row_start = next_row;
                    next_row = next_row.saturating_add(repeated(event, b"number-rows-repeated"));
                    next_col = 1;
                }
                b"table-cell" | b"covered-table-cell" if table_depth == 1 => {
                    cell_start_col = next_col;
                    cell_end_col = next_col
                        .saturating_add(repeated(event, b"number-columns-repeated"))
                        .saturating_sub(1);
                    next_col = cell_end_col + 1;
                    cell_valued = has_value_attribute(event);
                }
                _ => {}
            },
            Event::Empty(event)
                if table_depth == 1
                    && matches!(
                        local_name(event.name().as_ref().as_bytes()),
                        b"table-row" | b"table-cell" | b"covered-table-cell"
                    ) =>
            {
                match local_name(event.name().as_ref().as_bytes()) {
                    b"table-row" => {
                        row_start = next_row;
                        next_row =
                            next_row.saturating_add(repeated(event, b"number-rows-repeated"));
                        next_col = 1;
                    }
                    _ => {
                        cell_start_col = next_col;
                        cell_end_col = next_col
                            .saturating_add(repeated(event, b"number-columns-repeated"))
                            .saturating_sub(1);
                        next_col = cell_end_col + 1;
                        if has_value_attribute(event) {
                            record_valued_cell(
                                &mut bounds,
                                row_start,
                                next_row.saturating_sub(1),
                                cell_start_col,
                                cell_end_col,
                            )?;
                        }
                    }
                }
            }
            Event::Text(event) if table_depth == 1 && is_valued(cell_valued, event) => {
                cell_valued = true;
            }
            Event::End(event) => match local_name(event.name().as_ref().as_bytes()) {
                b"table-cell" | b"covered-table-cell" if table_depth == 1 => {
                    if cell_valued {
                        record_valued_cell(
                            &mut bounds,
                            row_start,
                            next_row.saturating_sub(1),
                            cell_start_col,
                            cell_end_col,
                        )?;
                        cell_valued = false;
                    }
                }
                b"table" => {
                    table_depth = table_depth.saturating_sub(1);
                    if table_depth == 0 {
                        break;
                    }
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    bounds.check()
}

fn record_valued_cell(
    bounds: &mut Bounds,
    row_start: u64,
    row_end: u64,
    col_start: u64,
    col_end: u64,
) -> Result<(), ReadError> {
    bounds.add(row_start, col_start)?;
    bounds.add(row_end.max(row_start), col_end.max(col_start))
}

/// An ODS repeat count (`table:number-rows-repeated` and friends): at
/// least 1, garbage counts as 1.
fn repeated(event: &BytesStart<'_>, name: &[u8]) -> u64 {
    attribute(event, name)
        .and_then(|text| text.trim().parse::<u64>().ok())
        .unwrap_or(1)
        .max(1)
}

/// Whether a cell start tag declares a value on the tag itself, as opposed
/// to one written as cell text.
fn has_value_attribute(event: &BytesStart<'_>) -> bool {
    event.attributes().any(|attr| {
        attr.is_ok_and(|attr| {
            matches!(
                local_name(attr.key.as_ref().as_bytes()),
                b"value"
                    | b"string-value"
                    | b"date-value"
                    | b"time-value"
                    | b"boolean-value"
                    | b"percentage-value"
                    | b"currency"
                    | b"formula"
            )
        })
    })
}

/// Whether a text node makes the current cell valued.
fn is_valued(cell_valued: bool, event: &quick_xml::events::BytesText<'_>) -> bool {
    cell_valued || !event.as_ref().chars().all(|c| c.is_whitespace())
}

/// The part of a qualified XML name after its prefix (`table:table-row`
/// is a `table-row`).
fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&byte| byte == b':') {
        Some(index) => &name[index + 1..],
        None => name,
    }
}

/// An attribute value by local name, regardless of prefix.
fn attribute(event: &BytesStart<'_>, local: &[u8]) -> Option<String> {
    for attr in event.attributes() {
        let attr = attr.ok()?;
        if local_name(attr.key.as_ref().as_bytes()) == local {
            return Some(attr.value.into_owned());
        }
    }
    None
}

/// An xlsx cell reference (`XFD1048576`) as 1-based `(row, column)`.
fn parse_cell_ref(reference: &str) -> Option<(u64, u64)> {
    let text = reference;
    let split = text.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, digits) = text.split_at(split);
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    let row: u64 = digits.parse().ok()?;
    let mut column = 0u64;
    for byte in letters.bytes() {
        column = column
            .checked_mul(26)?
            .checked_add(u64::from(byte.to_ascii_uppercase() - b'A' + 1))?;
    }
    (row > 0 && column > 0).then_some((row, column))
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn write_zip(path: &Path, entries: &[(&str, &str)]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default().compression_level(Some(6));
        for (name, content) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }

    fn xlsx(sheet_data: &str) -> Vec<(&'static str, String)> {
        vec![
            (
                "xl/workbook.xml",
                "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
                 xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">\
                 <sheets><sheet name=\"Sheet1\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"
                    .to_owned(),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
                 <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" \
                 Target=\"worksheets/sheet1.xml\"/></Relationships>"
                    .to_owned(),
            ),
            (
                "xl/worksheets/sheet1.xml",
                format!(
                    "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
                     <sheetData>{sheet_data}</sheetData></worksheet>"
                ),
            ),
        ]
    }

    fn xlsx_path(dir: &Path, sheet_data: &str) -> std::path::PathBuf {
        let path = dir.join("book.xlsx");
        let entries = xlsx(sheet_data);
        let borrowed: Vec<(&str, &str)> = entries.iter().map(|(a, b)| (*a, b.as_str())).collect();
        write_zip(&path, &borrowed);
        path
    }

    #[test]
    fn xlsx_corner_cells_are_refused_before_densifying() {
        let dir = tempfile::tempdir().unwrap();
        let path = xlsx_path(
            dir.path(),
            "<row r=\"1\"><c r=\"A1\" t=\"n\"><v>1</v></c></row>\
             <row r=\"1048576\"><c r=\"XFD1048576\" t=\"n\"><v>2</v></c></row>",
        );
        assert_eq!(read_rows(&path), Err(ReadError::TooManyRows));
    }

    #[test]
    fn xlsx_wide_sparse_box_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = xlsx_path(
            dir.path(),
            "<row r=\"1\"><c r=\"A1\" t=\"n\"><v>1</v></c></row>\
             <row r=\"100000\"><c r=\"XFD100000\" t=\"n\"><v>2</v></c></row>",
        );
        // Height and width pass their own caps; the area does not.
        assert_eq!(read_rows(&path), Err(ReadError::TooManyRows));
    }

    #[test]
    fn xlsx_small_sheet_reads_normally() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.xlsx");
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let worksheet = workbook.add_worksheet();
        worksheet.write_number(0, 0, 1.0).unwrap();
        worksheet.write_number(0, 1, 2.0).unwrap();
        worksheet.write_number(1, 0, 3.0).unwrap();
        worksheet.write_number(1, 1, 4.0).unwrap();
        workbook.save(&path).unwrap();
        let rows = read_rows(&path).unwrap();
        let cells: Vec<Vec<String>> = rows.into_iter().map(|(_, cells)| cells).collect();
        assert_eq!(
            cells,
            vec![
                vec!["1".to_owned(), "2".to_owned()],
                vec!["3".to_owned(), "4".to_owned()]
            ]
        );
    }

    fn ods_path(dir: &Path, table_body: &str) -> std::path::PathBuf {
        let path = dir.join("book.ods");
        let content = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <office:document-content \
             xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
             xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
             xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" office:version=\"1.2\">\
             <office:body><office:spreadsheet><table:table table:name=\"Sheet1\">\
             {table_body}\
             </table:table></office:spreadsheet></office:body></office:document-content>"
        );
        write_zip(&path, &[("content.xml", &content)]);
        path
    }

    #[test]
    fn ods_trailing_empty_repeats_stay_within_limits() {
        let dir = tempfile::tempdir().unwrap();
        let path = ods_path(
            dir.path(),
            "<table:table-row><table:table-cell office:value-type=\"float\" \
             office:value=\"42\"><text:p>42</text:p></table:table-cell></table:table-row>\
             <table:table-row table:number-rows-repeated=\"100000000\">\
             <table:table-cell/></table:table-row>",
        );
        assert_eq!(prescan_ods(&path), Ok(()));
    }

    #[test]
    fn ods_valued_far_row_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = ods_path(
            dir.path(),
            "<table:table-row table:number-rows-repeated=\"200000\">\
             <table:table-cell office:value-type=\"float\" office:value=\"42\">\
             <text:p>42</text:p></table:table-cell></table:table-row>",
        );
        assert_eq!(prescan_ods(&path), Err(ReadError::TooManyRows));
    }

    #[test]
    fn ods_wide_valued_box_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = ods_path(
            dir.path(),
            "<table:table-row table:number-rows-repeated=\"100000\">\
             <table:table-cell office:value-type=\"float\" office:value=\"1\">\
             <text:p>1</text:p></table:table-cell>\
             <table:table-cell table:number-columns-repeated=\"40000\" \
             office:value-type=\"float\" office:value=\"2\">\
             <text:p>2</text:p></table:table-cell></table:table-row>",
        );
        assert_eq!(prescan_ods(&path), Err(ReadError::TooManyRows));
    }
}
