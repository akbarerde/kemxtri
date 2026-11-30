//! Projects and wristbands. Every command is `async`, so it runs off the
//! main thread and never blocks the window.

use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{
    ProjectDto, ProjectInput, Projects, ProjectsError, WristbandDto, WristbandInput,
};
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::{cascade, wristband};

/// Runs `f` against the projects facade over the locked database.
pub fn with_projects<T>(
    state: &AppState,
    f: impl FnOnce(&Projects) -> Result<T, ProjectsError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let projects = Projects::new(&conn, &SystemClock);
    f(&projects).map_err(CommandError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectDto>, CommandError> {
    with_projects(&state, |p| p.list_projects())
}

#[tauri::command]
#[specta::specta]
pub async fn get_project(
    state: State<'_, AppState>,
    id: String,
) -> Result<ProjectDto, CommandError> {
    with_projects(&state, |p| p.get_project(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn create_project(
    state: State<'_, AppState>,
    input: ProjectInput,
) -> Result<ProjectDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let project = Projects::new(&conn, &SystemClock).create_project(input)?;
    crate::sync::projects::edit(&conn, &project.id)?;
    crate::server_link::sync_project(&conn, &project.id)?;
    tx.commit()?;
    Ok(project)
}

#[tauri::command]
#[specta::specta]
pub async fn update_project(
    state: State<'_, AppState>,
    id: String,
    input: ProjectInput,
) -> Result<ProjectDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    crate::sync::projects::edit(&conn, &id)?;
    let project = Projects::new(&conn, &SystemClock).update_project(&id, input)?;
    crate::server_link::sync_project(&conn, &project.id)?;
    tx.commit()?;
    Ok(project)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_project(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    cascade::delete_project(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn list_wristbands(
    state: State<'_, AppState>,
    project_id: Option<String>,
) -> Result<Vec<WristbandDto>, CommandError> {
    with_projects(&state, |p| p.list_wristbands(project_id.as_deref()))
}

#[tauri::command]
#[specta::specta]
pub async fn get_wristband(
    state: State<'_, AppState>,
    id: String,
) -> Result<WristbandDto, CommandError> {
    with_projects(&state, |p| p.get_wristband(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn add_wristband(
    state: State<'_, AppState>,
    project_id: String,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    wristband::create(&state, &project_id, input)
}

#[tauri::command]
#[specta::specta]
pub async fn update_wristband(
    state: State<'_, AppState>,
    id: String,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    wristband::update(&state, &id, input)
}

#[tauri::command]
#[specta::specta]
pub async fn delete_wristband(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    cascade::delete_wristband(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn list_categories(state: State<'_, AppState>) -> Result<Vec<String>, CommandError> {
    with_projects(&state, |p| p.list_categories())
}
