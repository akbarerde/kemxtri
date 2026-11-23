//! State shared with Tauri commands.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use rusqlite::Connection;

use crate::error::CommandError;

/// Application-wide state managed by Tauri.
pub struct AppState {
    /// The single SQLite connection; commands lock it briefly.
    pub db: Mutex<Connection>,
    /// `%APPDATA%\KEMXTRI`.
    pub data_dir: PathBuf,
    /// `%APPDATA%\KEMXTRI\assets`: content-addressed artwork files.
    pub assets_dir: PathBuf,
}

impl AppState {
    /// Locks the database connection for one command.
    pub fn lock_db(&self) -> Result<MutexGuard<'_, Connection>, CommandError> {
        self.db
            .lock()
            .map_err(|_| CommandError::database("database lock poisoned"))
    }
}
