//! Sign-in storage: the session token in the OS keychain, the device id and
//! the server URL in the settings file.

use kemxtri_desktop_session as session;
use tauri::State;

use crate::state::{AppState, BACKUP_SERVER};

/// IPC: revokes the current Core session and finishes OIDC logout in the system browser.
#[tauri::command]
#[specta::specta]
pub async fn session_browser_logout(
    state: State<'_, AppState>,
    server_url: String,
) -> Result<bool, String> {
    let current = session::server_url(&state.data_dir, state.default_server_url);
    if server_url != current {
        return Err("The server address changed during sign-out.".into());
    }
    let token = session::get_session(&state.keychain_id, &current)?.ok_or("No saved session")?;
    tauri::async_runtime::spawn_blocking(move || session::sign_out_browser(&current, &token))
        .await
        .map_err(|_| "Could not complete browser sign-out".to_owned())?
}

/// IPC: retries provider logout after Core has revoked the session.
#[tauri::command]
#[specta::specta]
pub async fn session_browser_retry_logout(
    state: State<'_, AppState>,
    server_url: String,
) -> Result<bool, String> {
    let current = session::server_url(&state.data_dir, state.default_server_url);
    if server_url != current {
        return Err("The server address changed during sign-out.".into());
    }
    tauri::async_runtime::spawn_blocking(move || session::retry_browser_logout(&current))
        .await
        .map_err(|_| "Could not retry browser sign-out".to_owned())?
}

/// IPC: signs in with the system browser for the currently configured server.
#[tauri::command]
#[specta::specta]
pub async fn session_browser(
    state: State<'_, AppState>,
    server_url: String,
) -> Result<String, String> {
    let current = session::server_url(&state.data_dir, state.default_server_url);
    if server_url != current {
        return Err("The server address changed during sign-in.".into());
    }
    tauri::async_runtime::spawn_blocking(move || session::sign_in_browser(&current, "console"))
        .await
        .map_err(|_| "Could not complete browser sign-in".to_owned())?
}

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
    let _guard = BACKUP_SERVER
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    session::set_server_url(
        &state.data_dir,
        &state.keychain_id,
        state.default_server_url,
        &url,
    )
}
