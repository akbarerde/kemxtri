//! State shared with Tauri commands.

use std::path::PathBuf;

/// Application-wide state managed by Tauri.
pub struct AppState {
    /// `%APPDATA%\KEMXTRI Console`: the log, the settings file and the lock.
    pub data_dir: PathBuf,
    /// Names this app's entry in the OS keychain.
    pub keychain_id: String,
    /// The server URL used until the user saves another.
    pub default_server_url: &'static str,
}
