//! A wristband's data: QR codes, numbers, the code list and the lock.
//! Every command is `async`, so file and database work never blocks the
//! window.

use std::path::Path;

use kemxtri_dataset::{
    CodeCheckDto, DatasetDto, NumberFormatDto, QrFormatDto, QrSourceDto, RecordsPageDto, TableDto,
    column_rows, read_table,
};
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::dataset;

/// Typed or pasted codes as `(line number, line)`.
fn lines(text: &str) -> Vec<(u32, String)> {
    text.split('\n')
        .enumerate()
        .map(|(i, line)| (i as u32 + 1, line.to_owned()))
        .collect()
}

#[tauri::command]
#[specta::specta]
pub async fn get_dataset(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<DatasetDto, CommandError> {
    dataset::dataset(&state, &wristband_id)
}

#[tauri::command]
#[specta::specta]
pub async fn set_number_format(
    state: State<'_, AppState>,
    wristband_id: String,
    format: NumberFormatDto,
) -> Result<DatasetDto, CommandError> {
    dataset::set_number_format(&state, &wristband_id, format)
}

/// Replaces the QR codes with as many new random codes as the quantity.
#[tauri::command]
#[specta::specta]
pub async fn generate_qr_codes(
    state: State<'_, AppState>,
    wristband_id: String,
    format: QrFormatDto,
) -> Result<DatasetDto, CommandError> {
    dataset::generate_qr(&state, &wristband_id, format)
}

/// The columns of a CSV or spreadsheet file, for choosing the code column.
#[tauri::command]
#[specta::specta]
pub async fn read_code_table(path: String) -> Result<TableDto, CommandError> {
    Ok(read_table(Path::new(&path))?)
}

#[tauri::command]
#[specta::specta]
pub async fn check_code_file(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
    column: u32,
    has_header: bool,
    append: bool,
) -> Result<CodeCheckDto, CommandError> {
    let rows = column_rows(Path::new(&path), column, has_header)?;
    dataset::check_rows(&state, &wristband_id, rows, append)
}

#[tauri::command]
#[specta::specta]
pub async fn check_typed_codes(
    state: State<'_, AppState>,
    wristband_id: String,
    text: String,
    append: bool,
) -> Result<CodeCheckDto, CommandError> {
    dataset::check_rows(&state, &wristband_id, lines(&text), append)
}

/// Stores a file's codes (replacing or adding) and sets the quantity.
#[tauri::command]
#[specta::specta]
pub async fn put_code_file(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
    column: u32,
    has_header: bool,
    append: bool,
) -> Result<DatasetDto, CommandError> {
    let rows = column_rows(Path::new(&path), column, has_header)?;
    dataset::put_rows(&state, &wristband_id, rows, QrSourceDto::Imported, append)
}

/// Stores typed or pasted codes (replacing or adding) and sets the
/// quantity.
#[tauri::command]
#[specta::specta]
pub async fn put_typed_codes(
    state: State<'_, AppState>,
    wristband_id: String,
    text: String,
    append: bool,
) -> Result<DatasetDto, CommandError> {
    dataset::put_rows(
        &state,
        &wristband_id,
        lines(&text),
        QrSourceDto::Manual,
        append,
    )
}

/// A page of the code list (`limit` is capped at 1,000).
#[tauri::command]
#[specta::specta]
pub async fn list_records(
    state: State<'_, AppState>,
    wristband_id: String,
    offset: u32,
    limit: u32,
) -> Result<RecordsPageDto, CommandError> {
    dataset::records(&state, &wristband_id, offset, limit)
}

/// Writes the code list as CSV to `path`.
#[tauri::command]
#[specta::specta]
pub async fn export_codes_csv(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
) -> Result<(), CommandError> {
    let csv = dataset::codes_csv(&state, &wristband_id)?;
    std::fs::write(&path, csv).map_err(|e| CommandError::Validation {
        field: "file".into(),
        message: format!("The file can't be saved ({e})."),
    })
}

/// Unlocks an exported wristband (the UI confirms first); logged.
#[tauri::command]
#[specta::specta]
pub async fn unlock_dataset(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<DatasetDto, CommandError> {
    dataset::unlock(&state, &wristband_id)
}
