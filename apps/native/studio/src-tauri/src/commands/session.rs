//! Sign-in storage: the session token in the OS keychain, the device id and
//! the server URL in the settings file.

use kemxtri_desktop_session as session;
use tauri::State;

use crate::state::AppState;

/// IPC: the saved session token, if any.
#[tauri::command]
#[specta::specta]
pub fn session_get(
    state: State<'_, AppState>,
    server_url: Option<String>,
) -> Result<Option<String>, String> {
    let current = session::server_url(&state.data_dir, state.default_server_url);
    if server_url
        .as_deref()
        .is_some_and(|expected| expected != current)
    {
        return Ok(None);
    }
    session::get_session(&state.keychain_id, &current)
}

/// IPC: saves the session token.
#[tauri::command]
#[specta::specta]
pub fn session_set(
    state: State<'_, AppState>,
    token: String,
    server_url: Option<String>,
) -> Result<(), String> {
    let current = session::server_url(&state.data_dir, state.default_server_url);
    if server_url
        .as_deref()
        .is_some_and(|expected| expected != current)
    {
        return Err("The server address changed during sign-in.".into());
    }
    session::set_session(&state.keychain_id, &current, &token)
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
    session::set_server_url(
        &state.data_dir,
        &state.keychain_id,
        state.default_server_url,
        &url,
    )
}
