//! Shared projects: the list with who holds what, opening a project of the
//! server read-only, checking one out to edit and checking it in.

use tauri::{AppHandle, State};

use super::blocking;
use crate::error::CommandError;
use crate::state::AppState;
use crate::sync::projects::{self, CheckInDto, ProjectAccessDto, SharedProjectsDto};

/// IPC: every project, the server's and this PC's, with its lock.
#[tauri::command]
#[specta::specta]
pub async fn shared_projects(app: AppHandle) -> Result<SharedProjectsDto, CommandError> {
    blocking(app, projects::shared_projects).await
}

/// IPC: brings the server's latest version of a project to this PC to read.
#[tauri::command]
#[specta::specta]
pub async fn open_shared_project(app: AppHandle, project_id: String) -> Result<(), CommandError> {
    blocking(app, move |state| projects::open_shared(state, &project_id)).await
}

/// IPC: checks a project out so it can be edited here.
#[tauri::command]
#[specta::specta]
pub async fn edit_project(app: AppHandle, project_id: String) -> Result<(), CommandError> {
    blocking(app, move |state| projects::edit_project(state, &project_id)).await
}

/// IPC: Done editing: checks the project in and lets go of it.
#[tauri::command]
#[specta::specta]
pub async fn done_editing(app: AppHandle, project_id: String) -> Result<CheckInDto, CommandError> {
    blocking(app, move |state| {
        projects::check_in(state, &project_id, true, None)
    })
    .await
}

/// IPC: checks the project in now, keeping it checked out.
#[tauri::command]
#[specta::specta]
pub async fn check_in_project(
    app: AppHandle,
    project_id: String,
) -> Result<CheckInDto, CommandError> {
    blocking(app, move |state| {
        projects::check_in(state, &project_id, false, None)
    })
    .await
}

/// IPC: whether the project can be edited on this PC.
#[tauri::command]
#[specta::specta]
pub async fn project_access(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<ProjectAccessDto, CommandError> {
    projects::access(&state, &project_id)
}
