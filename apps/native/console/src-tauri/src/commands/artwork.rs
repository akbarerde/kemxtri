//! Wristband artwork. Every command is `async`, so file and PDF work never
//! blocks the window.

use std::path::Path;

use kemxtri_artwork::{ArtworkDto, Artworks, ArtworksError};
use kemxtri_dataset::{Datasets, DatasetsError};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::Projects;
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;

/// Runs `f` against the artwork facade over the locked database.
pub fn with_artworks<T>(
    state: &AppState,
    f: impl FnOnce(&Artworks) -> Result<T, ArtworksError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let artworks = Artworks::new(&conn, &SystemClock, &state.assets_dir);
    f(&artworks).map_err(CommandError::from)
}

/// Imports the PDF at `path` as the artwork of `wristband_id`, replacing any
/// earlier one.
#[tauri::command]
#[specta::specta]
pub async fn import_artwork(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
) -> Result<ArtworkDto, CommandError> {
    let path = Path::new(&path);
    let metadata = std::fs::metadata(path).map_err(|_| CommandError::NotFound {
        message: "File not found".into(),
    })?;
    if !metadata.is_file() {
        return Err(CommandError::NotFound {
            message: "File not found".into(),
        });
    }
    Artworks::check_size(metadata.len())?;
    let bytes = std::fs::read(path).map_err(|e| CommandError::NotFound {
        message: format!("File not found ({e})"),
    })?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let conn = state.lock_db()?;
    Projects::new(&conn, &SystemClock).get_wristband(&wristband_id)?;
    ensure_unlocked(&conn, &wristband_id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir)
        .import(&wristband_id, &file_name, &bytes)
        .map_err(CommandError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn get_artwork(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<Option<ArtworkDto>, CommandError> {
    with_artworks(&state, |a| a.get(&wristband_id))
}

#[tauri::command]
#[specta::specta]
pub async fn remove_artwork(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    ensure_unlocked(&conn, &wristband_id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir)
        .remove(&wristband_id)
        .map_err(CommandError::from)
}

/// An exported (locked) wristband keeps its artwork.
fn ensure_unlocked(conn: &rusqlite::Connection, wristband_id: &str) -> Result<(), CommandError> {
    if Datasets::new(conn, &SystemClock).is_locked(wristband_id)? {
        return Err(DatasetsError::Locked { what: "artwork" }.into());
    }
    Ok(())
}
