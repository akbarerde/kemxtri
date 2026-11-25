//! Content-addressed asset folder: `<root>/<sha256>.<extension>`.

use std::collections::BTreeSet;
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

    fn remove_except(&self, keep: &BTreeSet<String>) -> Result<u32, String> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e.to_string()),
        };
        let mut removed = 0;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stale = (is_asset_name(&name) && !keep.contains(&name)) || is_partial_name(&name);
            if stale && entry.path().is_file() && fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
        Ok(removed)
    }
}

/// `<64 hex>.<pdf|png|jpg>`.
fn is_asset_name(name: &str) -> bool {
    name.split_once('.').is_some_and(|(hash, extension)| {
        hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(extension, "pdf" | "png" | "jpg")
    })
}

/// `<64 hex>.<pid>.<nanos>.tmp`, left by an import that stopped midway.
fn is_partial_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    matches!(parts.as_slice(), [hash, pid, nanos, "tmp"]
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit())
            && !nanos.is_empty() && nanos.bytes().all(|b| b.is_ascii_digit()))
}
