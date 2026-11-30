//! Sign-in storage: the session token in the OS keychain, the device id and
//! the server URL in the settings file.

use kemxtri_desktop_session as session;
use tauri::State;

use crate::state::AppState;

/// IPC: the saved session token, if any.
#[tauri::command]
#[specta::specta]
pub fn session_get(state: State<'_, AppState>) -> Result<Option<String>, String> {
    session::get_session(&state.keychain_id)
}

/// IPC: saves the session token.
#[tauri::command]
#[specta::specta]
pub fn session_set(state: State<'_, AppState>, token: String) -> Result<(), String> {
    session::set_session(&state.keychain_id, &token)
}

/// IPC: removes the saved session token.
#[tauri::command]
#[specta::specta]
pub fn session_clear(state: State<'_, AppState>) -> Result<(), String> {
    session::clear_session(&state.keychain_id)
}

/// IPC: this PC's device id (made on first use).
#[tauri::command]
#[specta::specta]
pub fn device_id(state: State<'_, AppState>) -> String {
    session::device_id(&state.data_dir)
}

/// IPC: the server URL setting.
#[tauri::command]
#[specta::specta]
pub fn server_url_get(state: State<'_, AppState>) -> String {
    session::server_url(&state.data_dir, state.default_server_url)
}

/// IPC: saves the server URL setting (empty goes back to the default).
#[tauri::command]
#[specta::specta]
pub fn server_url_set(state: State<'_, AppState>, url: String) -> Result<(), String> {
    session::set_server_url(&state.data_dir, &url)
}
