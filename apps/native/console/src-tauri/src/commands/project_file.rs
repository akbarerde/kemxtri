//! Project files: export one project to a `.kemxtri` file and import it.

use std::path::Path;

use tauri::{AppHandle, Manager};

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::project_file::{
    self, ImportedProjectDto, ProjectFileDto, ProjectFileSummaryDto,
};

/// Writes the project to `path` (a `.kemxtri` file).
#[tauri::command]
#[specta::specta]
pub async fn export_project(
    app: AppHandle,
    project_id: String,
    path: String,
) -> Result<ProjectFileDto, CommandError> {
    blocking(app, move |state| {
        project_file::export(state, &project_id, Path::new(&path))
    })
    .await
}

/// Checks a project file and says what it holds.
#[tauri::command]
#[specta::specta]
pub async fn inspect_project_file(
    app: AppHandle,
    path: String,
) -> Result<ProjectFileSummaryDto, CommandError> {
    blocking(app, move |state| {
        project_file::inspect(state, Path::new(&path))
    })
    .await
}

/// Imports the project in `path`; a project already here is replaced only
/// with `replace`.
#[tauri::command]
#[specta::specta]
pub async fn import_project(
    app: AppHandle,
    path: String,
    replace: bool,
) -> Result<ImportedProjectDto, CommandError> {
    blocking(app, move |state| {
        project_file::import(state, Path::new(&path), replace)
    })
    .await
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
