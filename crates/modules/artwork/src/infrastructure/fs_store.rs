//! Content-addressed asset folder: `<root>/<sha256>.<extension>`.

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

    fn path(&self, sha256: &str, extension: &str) -> Result<PathBuf, String> {
        // Only a hex digest and a known extension may name a file, so
        // nothing escapes the folder.
        let valid = sha256.len() == 64
            && sha256.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(extension, "pdf" | "png" | "jpg");
        if valid {
            Ok(self.root.join(format!("{sha256}.{extension}")))
        } else {
            Err(format!("invalid asset id: {sha256}"))
        }
    }
}

impl AssetStore for FsAssetStore {
    fn put(&self, bytes: &[u8], extension: &str) -> Result<String, String> {
        let sha256: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let target = self.path(&sha256, extension)?;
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

    fn read(&self, sha256: &str, extension: &str) -> Result<Vec<u8>, String> {
        fs::read(self.path(sha256, extension)?).map_err(|e| e.to_string())
    }
}
