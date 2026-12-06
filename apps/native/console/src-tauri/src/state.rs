//! State shared with Tauri commands.

use std::path::PathBuf;
use std::sync::Mutex;

/// Serializes server changes with cleanup of the shared backup mirror.
pub(crate) static BACKUP_SERVER: Mutex<()> = Mutex::new(());

/// Application-wide state managed by Tauri.
pub struct AppState {
    /// `%APPDATA%\KEMXTRI Console`: the log, the settings file and the lock.
    pub data_dir: PathBuf,
    /// Names this app's entry in the OS keychain.
    pub keychain_id: String,
    /// The server URL used until the user saves another.
    pub default_server_url: &'static str,
}
