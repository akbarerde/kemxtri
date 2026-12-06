//! Data files written for a generation run.

use rust_xlsxwriter::Workbook;

/// An XLSX workbook with one sheet "Data": `names` as the header row, then
/// `rows`, every cell as text.
pub(crate) fn xlsx(names: &[String], rows: &[Vec<String>]) -> Result<Vec<u8>, String> {
    let text = |e: rust_xlsxwriter::XlsxError| e.to_string();
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Data").map_err(text)?;
    for (col, name) in names.iter().enumerate() {
        sheet.write_string(0, col as u16, name).map_err(text)?;
    }
    for (r, cells) in rows.iter().enumerate() {
        for (col, cell) in cells.iter().enumerate() {
            if !cell.is_empty() {
                sheet
                    .write_string(r as u32 + 1, col as u16, cell)
                    .map_err(text)?;
            }
        }
    }
    workbook.save_to_buffer().map_err(text)
}
