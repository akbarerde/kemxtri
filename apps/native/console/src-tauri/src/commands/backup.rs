//! Backups of all data: info, back up now, check a file, restore.

use std::path::Path;

use tauri::{AppHandle, Manager, State};

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::backup::{self, BackupFileDto, BackupInfoDto, BackupSummaryDto};

/// The data and backup folders and the newest backup.
#[tauri::command]
#[specta::specta]
pub async fn backup_info(state: State<'_, AppState>) -> Result<BackupInfoDto, CommandError> {
    backup::info(&state)
}

/// Writes a backup of all data to `path` (a `.zip`).
#[tauri::command]
#[specta::specta]
pub async fn backup_now(app: AppHandle, path: String) -> Result<BackupFileDto, CommandError> {
    blocking(app, move |state| {
        backup::backup_now(state, Path::new(&path))
    })
    .await
}

/// Checks that `path` is a backup this version can restore.
#[tauri::command]
#[specta::specta]
pub async fn inspect_backup(
    app: AppHandle,
    path: String,
) -> Result<BackupSummaryDto, CommandError> {
    blocking(app, move |state| backup::inspect(state, Path::new(&path))).await
}

/// Replaces all data with the backup at `path`, backing up the current
/// data first.
#[tauri::command]
#[specta::specta]
pub async fn restore_backup(app: AppHandle, path: String) -> Result<(), CommandError> {
    blocking(app, move |state| backup::restore(state, Path::new(&path))).await
}

/// Runs file-heavy work off the async runtime.
async fn blocking<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppState) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<AppState>()))
        .await
        .map_err(|error| CommandError::database(error.to_string()))?
}
