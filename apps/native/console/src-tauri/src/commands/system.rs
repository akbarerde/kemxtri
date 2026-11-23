//! System information about the running app.

use serde::Serialize;

use crate::db::applied_migrations;
use crate::error::CommandError;
use crate::state::AppState;

/// What the app reports about itself.
#[derive(Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// The app version from `Cargo.toml`.
    pub version: String,
    /// The folder holding the database and assets.
    pub data_dir: String,
    /// The highest applied migration per module.
    pub schema: Vec<SchemaVersion>,
}

/// The applied schema version of one module.
#[derive(Debug, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SchemaVersion {
    pub module: String,
    pub version: u32,
}

/// Builds [`AppInfo`] from the shared state.
pub fn app_info_from(state: &AppState) -> Result<AppInfo, CommandError> {
    let conn = state
        .db
        .lock()
        .map_err(|_| CommandError::Database("database lock poisoned".into()))?;
    let schema = applied_migrations(&conn)?
        .into_iter()
        .map(|m| SchemaVersion {
            module: m.module,
            version: m.version,
        })
        .collect();
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        data_dir: state.data_dir.display().to_string(),
        schema,
    })
}

/// IPC: returns [`AppInfo`].
#[tauri::command]
#[specta::specta]
pub fn app_info(state: tauri::State<'_, AppState>) -> Result<AppInfo, CommandError> {
    app_info_from(&state)
}
