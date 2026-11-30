//! System information about the running app.

use serde::Serialize;

use crate::state::AppState;

/// What the app reports about itself.
#[derive(Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// The app version from `Cargo.toml`.
    pub version: String,
    /// The folder holding the log and the settings file.
    pub data_dir: String,
}

/// IPC: returns [`AppInfo`].
#[tauri::command]
#[specta::specta]
pub fn app_info(state: tauri::State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        data_dir: state.data_dir.display().to_string(),
    }
}
