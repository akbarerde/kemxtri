//! Wristband artwork. Every command is `async`, so file and PDF work never
//! blocks the window.

use kemxtri_kernel::message::Message;
use std::path::Path;

use kemxtri_artwork::{ArtworkDto, ArtworkFileDto, ArtworkFitDto, Artworks, ArtworksError};
use kemxtri_dataset::{Datasets, DatasetsError, Locked};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::Projects;
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::status;

/// Runs `f` against the artwork facade over the locked database.
pub fn with_artworks<T>(
    state: &AppState,
    f: impl FnOnce(&Artworks) -> Result<T, ArtworksError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let artworks = Artworks::new(&conn, &SystemClock, &state.assets_dir);
    f(&artworks).map_err(CommandError::from)
}

/// Reads the file at `path` after checking it exists and is at most 5 MB.
/// Returns its base name and bytes.
fn read_file(path: &str) -> Result<(String, Vec<u8>), CommandError> {
    let path = Path::new(path);
    let not_found = || CommandError::not_found(Message::new("error.fileNotFound"));
    let metadata = std::fs::metadata(path).map_err(|_| not_found())?;
    if !metadata.is_file() {
        return Err(not_found());
    }
    Artworks::check_size(metadata.len())?;
    let bytes = std::fs::read(path).map_err(|e| {
        CommandError::not_found(
            Message::new("error.fileNotFoundDetail").with("detail", e.to_string()),
        )
    })?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((file_name, bytes))
}

/// Checks the PDF, PNG or JPG at `path` without importing it: its kind,
/// size and whether it is already 225 × 20 mm.
#[tauri::command]
#[specta::specta]
pub async fn inspect_artwork_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<ArtworkFileDto, CommandError> {
    let (file_name, bytes) = read_file(&path)?;
    state.remember_inspected(
        Path::new(&path),
        AppState::hash_bytes(&bytes),
        bytes.len() as u64,
    );
    with_artworks(&state, |a| a.inspect(&file_name, &bytes))
}

/// Imports the file at `path` as the artwork of `wristband_id`, replacing
/// any earlier one. Artwork that is not 225 × 20 mm needs `fit`.
#[tauri::command]
#[specta::specta]
pub async fn import_artwork(
    state: State<'_, AppState>,
    wristband_id: String,
    path: String,
    fit: Option<ArtworkFitDto>,
) -> Result<ArtworkDto, CommandError> {
    let (file_name, bytes) = read_file(&path)?;
    state.verify_inspected(
        Path::new(&path),
        &AppState::hash_bytes(&bytes),
        bytes.len() as u64,
    )?;
    let conn = state.lock_db()?;
    Projects::new(&conn, &SystemClock).get_wristband(&wristband_id)?;
    ensure_unlocked(&conn, &wristband_id)?;
    let artwork = Artworks::new(&conn, &SystemClock, &state.assets_dir).import(
        &wristband_id,
        &file_name,
        &bytes,
        fit,
    )?;
    status::sync(&conn, &state.assets_dir, &wristband_id)?;
    Ok(artwork)
}

/// Switches a non-exact artwork between Fill and Fit.
#[tauri::command]
#[specta::specta]
pub async fn set_artwork_fit(
    state: State<'_, AppState>,
    wristband_id: String,
    fit: ArtworkFitDto,
) -> Result<ArtworkDto, CommandError> {
    let conn = state.lock_db()?;
    ensure_unlocked(&conn, &wristband_id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir)
        .set_fit(&wristband_id, fit)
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
    Artworks::new(&conn, &SystemClock, &state.assets_dir).remove(&wristband_id)?;
    status::sync(&conn, &state.assets_dir, &wristband_id)
}

/// An exported (locked) wristband keeps its artwork.
fn ensure_unlocked(conn: &rusqlite::Connection, wristband_id: &str) -> Result<(), CommandError> {
    if Datasets::new(conn, &SystemClock).is_locked(wristband_id)? {
        return Err(DatasetsError::Locked {
            what: Locked::Artwork,
        }
        .into());
    }
    Ok(())
}
