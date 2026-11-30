//! The footer's view of the sync: is the server reachable, what waits to be
//! sent, and what the server refused.

use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::sync::{self, SyncStatusDto};

/// IPC: online or offline, the items waiting, and the failed ones.
#[tauri::command]
#[specta::specta]
pub async fn sync_status(state: State<'_, AppState>) -> Result<SyncStatusDto, CommandError> {
    sync::status_dto(&state)
}

/// IPC: looks for the server and sends what waits, now.
#[tauri::command]
#[specta::specta]
pub async fn sync_now() -> Result<(), CommandError> {
    sync::wake_now();
    Ok(())
}

/// IPC: sends a failed item again.
#[tauri::command]
#[specta::specta]
pub async fn sync_retry(state: State<'_, AppState>, id: f64) -> Result<(), CommandError> {
    sync::retry(&state, id as i64)
}

/// IPC: drops a failed item.
#[tauri::command]
#[specta::specta]
pub async fn sync_discard(state: State<'_, AppState>, id: f64) -> Result<(), CommandError> {
    sync::discard(&state, id as i64)
}
