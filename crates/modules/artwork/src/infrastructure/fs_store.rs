//! Content-addressed asset folder: `<root>/<sha256>.pdf`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::application::ports::AssetStore;

pub(crate) struct FsAssetStore {
    root: PathBuf,
}

impl FsAssetStore {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    fn path(&self, sha256: &str) -> Result<PathBuf, String> {
        // Only a hex digest may name a file, so nothing escapes the folder.
        if sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(self.root.join(format!("{sha256}.pdf")))
        } else {
            Err(format!("invalid asset id: {sha256}"))
        }
    }
}

impl AssetStore for FsAssetStore {
    fn put(&self, bytes: &[u8]) -> Result<String, String> {
        let sha256: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let target = self.path(&sha256)?;
        if target.exists() {
            return Ok(sha256);
        }
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let temp = self
            .root
            .join(format!("{sha256}.{}.{nanos}.tmp", std::process::id()));
        fs::write(&temp, bytes).map_err(|e| e.to_string())?;
        if let Err(error) = fs::rename(&temp, &target) {
            let _ = fs::remove_file(&temp);
            // Another import stored the same content first: that is fine.
            if !target.exists() {
                return Err(error.to_string());
            }
        }
        Ok(sha256)
    }

    fn read(&self, sha256: &str) -> Result<Vec<u8>, String> {
        fs::read(self.path(sha256)?).map_err(|e| e.to_string())
    }
}
