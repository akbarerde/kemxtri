//! Tauri commands: thin adapters from IPC to the application layer.

pub mod artwork;
pub mod backup;
pub mod canvas;
pub mod dashboard;
pub mod dataset;
pub mod finance;
pub mod generate;
pub mod history;
pub mod inventory;
pub mod organizer;
pub mod partners;
pub mod preview;
pub mod project_file;
pub mod projects;
pub mod purchasing;
pub mod reports;
pub mod sales;
pub mod system;

use tauri::{AppHandle, Manager};

use crate::error::CommandError;
use crate::state::AppState;

/// Runs file-heavy work off the async runtime.
pub(crate) async fn blocking<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&AppState) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<AppState>()))
        .await
        .map_err(|error| CommandError::database(error.to_string()))?
}
