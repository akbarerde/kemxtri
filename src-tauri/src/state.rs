//! State shared with Tauri commands.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard};

use kemxtri_kernel::message::Message;
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::error::CommandError;

/// Application-wide state managed by Tauri.
pub struct AppState {
    /// The single SQLite connection; commands lock it briefly.
    pub db: Mutex<Connection>,
    /// `%APPDATA%\KEMXTRI Studio`.
    pub data_dir: PathBuf,
    /// `%APPDATA%\KEMXTRI Studio\assets`: content-addressed artwork files.
    pub assets_dir: PathBuf,
    /// The running generation, if any (one at a time).
    pub generation: Generation,
    /// Files checked this session, by path: (SHA-256 hex, byte length). The
    /// import/restore commands re-verify the file still matches what the
    /// operator previewed before reading it again.
    pub pending_files: Mutex<HashMap<PathBuf, (String, u64)>>,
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

    /// Records the content checked at `path` (SHA-256 hex and length).
    pub fn remember_inspected(&self, path: &Path, digest: String, len: u64) {
        if let Ok(mut pending) = self.pending_files.lock() {
            pending.insert(path.to_path_buf(), (digest, len));
        }
    }

    /// Fails unless `path` still holds the content recorded at inspect time:
    /// never inspected this session, or changed since, is a conflict.
    pub fn verify_inspected(
        &self,
        path: &Path,
        digest: &str,
        len: u64,
    ) -> Result<(), CommandError> {
        let pending = self
            .pending_files
            .lock()
            .map_err(|_| CommandError::database("pending file lock poisoned"))?;
        match pending.get(path) {
            None => Err(CommandError::conflict(
                "file",
                Message::new("error.fileNotInspected"),
            )),
            Some((expected_digest, expected_len))
                if *expected_digest == digest && *expected_len == len =>
            {
                Ok(())
            }
            Some(_) => Err(CommandError::conflict(
                "file",
                Message::new("error.fileChanged"),
            )),
        }
    }

    /// Hashes the file at `path` streamed (no whole-file allocation),
    /// returning (SHA-256 hex, byte length).
    pub fn hash_file(path: &Path) -> Result<(String, u64), CommandError> {
        let mut file = std::fs::File::open(path).map_err(|e| {
            CommandError::not_found(
                Message::new("error.fileNotFoundDetail").with("detail", e.to_string()),
            )
        })?;
        let mut hasher = Sha256::new();
        let mut len: u64 = 0;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buffer).map_err(|e| {
                CommandError::not_found(
                    Message::new("error.fileNotFoundDetail").with("detail", e.to_string()),
                )
            })?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            len += read as u64;
        }
        Ok((format!("{:x}", hasher.finalize()), len))
    }

    /// SHA-256 hex of in-memory bytes.
    pub fn hash_bytes(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }
}
