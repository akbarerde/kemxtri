//! State shared with Tauri commands.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

use rusqlite::Connection;

use crate::error::CommandError;
use crate::workflows::organizer::SyncControl;

/// Application-wide state managed by Tauri.
pub struct AppState {
    /// The single SQLite connection; commands lock it briefly.
    pub db: Mutex<Connection>,
    /// `%APPDATA%\KEMXTRI`.
    pub data_dir: PathBuf,
    /// `%APPDATA%\KEMXTRI\assets`: content-addressed artwork files.
    pub assets_dir: PathBuf,
    /// The running generation, if any (one at a time).
    pub generation: Generation,
    pub(crate) organizer_sync: SyncControl,
}

/// Flags of the one generation that may run at a time.
#[derive(Default)]
pub struct Generation {
    pub running: AtomicBool,
    /// Shared with the worker thread that builds the sheets.
    pub cancel: Arc<AtomicBool>,
}

impl AppState {
    /// Locks the database connection for one command.
    pub fn lock_db(&self) -> Result<MutexGuard<'_, Connection>, CommandError> {
        self.db
            .lock()
            .map_err(|_| CommandError::database("database lock poisoned"))
    }
}
