//! What the facade needs from the outside world.

use crate::domain::ArtworkFacts;

/// Why a file could not be inspected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectFailure {
    Unreadable,
    Encrypted,
}

/// Reads the facts the artwork rules need from PDF bytes.
pub(crate) trait PdfInspector {
    fn inspect(&self, bytes: &[u8]) -> Result<ArtworkFacts, InspectFailure>;
}

/// Content-addressed file storage.
pub(crate) trait AssetStore {
    /// Stores `bytes` and returns their lowercase hex SHA-256. Storing the
    /// same content twice keeps one file.
    fn put(&self, bytes: &[u8]) -> Result<String, String>;
    /// The bytes stored under `sha256`.
    fn read(&self, sha256: &str) -> Result<Vec<u8>, String>;
}

/// An `artwork_artworks` row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ArtworkRecord {
    pub(crate) wristband_id: String,
    pub(crate) sha256: String,
    pub(crate) file_name: String,
    pub(crate) byte_size: u32,
    pub(crate) trim_width_mm: f64,
    pub(crate) trim_height_mm: f64,
    pub(crate) imported_at_ms: i64,
}

/// Persistence of one artwork per wristband.
pub(crate) trait ArtworkRepository {
    /// Inserts, or replaces the wristband's existing row.
    fn upsert(&self, record: &ArtworkRecord) -> Result<(), String>;
    fn get(&self, wristband_id: &str) -> Result<Option<ArtworkRecord>, String>;
    /// Deletes the row if there is one.
    fn delete(&self, wristband_id: &str) -> Result<(), String>;
}
