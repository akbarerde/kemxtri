//! Project files: export one project to a `.kemxtri` file and import it.

use std::path::Path;

use tauri::AppHandle;

use super::blocking;
use crate::error::CommandError;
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
