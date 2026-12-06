//! The Owner's copy of the server's backups (see `crate::backups`).

use tauri::{AppHandle, Manager};

use crate::backups::{self, BackupStatus};
use crate::state::AppState;

/// IPC: what was last pulled and when.
#[tauri::command]
#[specta::specta]
pub async fn backups_status(app: AppHandle) -> BackupStatus {
    tauri::async_runtime::spawn_blocking(move || backups::status(&app.state::<AppState>()))
        .await
        .unwrap_or_default()
}

/// IPC: pulls the newest backup now (Settings → Backups → Pull now).
#[tauri::command]
#[specta::specta]
pub async fn pull_backups_now(app: AppHandle) -> Result<BackupStatus, String> {
    tauri::async_runtime::spawn_blocking(move || backups::pull(&app.state::<AppState>()))
        .await
        .map_err(|error| error.to_string())
}

/// Starts the pull loop: a first look half a minute after the start, then
/// every six hours since the last try (half an hour after one that failed).
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(30));
        loop {
            let state = app.state::<AppState>();
            let current = backups::saved_status(&state);
            let wait = if current.state == "ok" {
                backups::EVERY
            } else {
                backups::RETRY
            };
            let due = current
                .last_attempt_ms
                .is_none_or(|last| backups::now_ms() - last >= wait.as_millis() as f64);
            if due {
                backups::pull(&state);
            }
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}
