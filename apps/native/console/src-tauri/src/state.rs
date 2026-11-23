//! State shared with Tauri commands.

use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;

/// Application-wide state managed by Tauri.
pub struct AppState {
    /// The single SQLite connection; commands lock it briefly.
    pub db: Mutex<Connection>,
    /// `%APPDATA%\Kemxtri`.
    pub data_dir: PathBuf,
}
