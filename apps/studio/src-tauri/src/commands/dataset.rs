//! A wristband's data: its columns and rows, imports, Create Data, CSV
//! export and the lock. Every command is `async`, so file and database
//! work never blocks the window.

use kemxtri_kernel::message::Message;
use std::path::Path;

use kemxtri_dataset::{
    AppendCheckDto, ColumnInput, DataDto, EditColumnsInput, RowsPageDto, TablePreviewDto,
    read_table,
};
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::dataset;

#[tauri::command]
#[specta::specta]
pub async fn get_data(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<DataDto, CommandError> {
    dataset::data(&state, &wristband_id)
}

#[tauri::command]
#[specta::specta]
pub async fn code_clashes(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<Vec<String>, CommandError> {
    crate::workflows::codes::clashes(&*state.lock_db()?, &wristband_id)
}

/// A CSV or spreadsheet file as the import dialog shows it.
#[tauri::command]
#[specta::specta]
pub async fn preview_data_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<TablePreviewDto, CommandError> {
    let (digest, len) = AppState::hash_file(Path::new(&path))?;
    state.remember_inspected(Path::new(&path), digest, len);
    Ok(read_table(Path::new(&path))?)
}

/// Replaces the data with the file's rows; the quantity becomes the row
/// count.
#[tauri::command]
#[specta::specta]
pub async fn import_data_file(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
    has_header: bool,
) -> Result<DataDto, CommandError> {
    dataset::import_file(&state, &wristband_id, &path, has_header)
}

/// What adding the file's rows to the imported data would do.
#[tauri::command]
#[specta::specta]
pub async fn check_data_append(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
    has_header: bool,
) -> Result<AppendCheckDto, CommandError> {
    dataset::check_append(&state, &wristband_id, &path, has_header)
}

/// Adds the file's rows after the imported data; the quantity grows by as
/// many. Existing rows never change. Allowed while locked.
#[tauri::command]
#[specta::specta]
pub async fn append_data_file(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
    has_header: bool,
) -> Result<DataDto, CommandError> {
    dataset::append_file(&state, &wristband_id, &path, has_header)
}

/// Checks Create Data columns against the quantity without storing.
#[tauri::command]
#[specta::specta]
pub async fn check_data_columns(
    state: State<'_, AppState>,
    wristband_id: String,
    columns: Vec<ColumnInput>,
) -> Result<(), CommandError> {
    dataset::check_columns(&state, &wristband_id, &columns)
}

/// Creates new data or edits the submitted columns.
#[tauri::command]
#[specta::specta]
pub async fn create_data(
    state: State<'_, AppState>,
    wristband_id: String,
    columns: Vec<ColumnInput>,
    edit: Option<EditColumnsInput>,
) -> Result<DataDto, CommandError> {
    dataset::create(&state, &wristband_id, &columns, edit.as_ref())
}

/// A page of rows (`limit` is capped at 1,000).
#[tauri::command]
#[specta::specta]
pub async fn list_data_rows(
    state: State<'_, AppState>,
    wristband_id: String,
    offset: u32,
    limit: u32,
) -> Result<RowsPageDto, CommandError> {
    dataset::rows(&state, &wristband_id, offset, limit)
}

/// Writes the data as CSV to `path` (chosen in a save dialog).
#[tauri::command]
#[specta::specta]
pub async fn export_data_csv(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
) -> Result<(), CommandError> {
    let csv = dataset::csv(&state, &wristband_id)?;
    std::fs::write(&path, csv).map_err(|e| {
        CommandError::validation(
            "file",
            Message::new("error.fileNotSaved").with("detail", e.to_string()),
        )
    })
}

/// Locks editing without recording an export.
#[tauri::command]
#[specta::specta]
pub async fn lock_data(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<DataDto, CommandError> {
    dataset::set_locked(&state, &wristband_id, true)
}

/// Unlocks a wristband (the UI confirms first); logged.
#[tauri::command]
#[specta::specta]
pub async fn unlock_data(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<DataDto, CommandError> {
    dataset::set_locked(&state, &wristband_id, false)
}
