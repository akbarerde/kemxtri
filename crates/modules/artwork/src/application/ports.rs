//! What the use cases need from the engine, the file system and storage.

use std::collections::BTreeSet;

use crate::domain::{ArtworkFacts, ArtworkKind, Placement};

/// Why a file could not be inspected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InspectFailure {
    /// Not a PDF, PNG or JPEG.
    Unsupported,
    UnreadablePdf,
    Encrypted,
    UnreadableImage,
    /// A JPEG shown turned or mirrored (EXIF orientation).
    RotatedImage,
    /// Decoded, the image would take more than 64 MB.
    ImageTooLarge,
}

/// Reads the facts the artwork rules need from a file's bytes.
pub(crate) trait ArtworkInspector {
    fn inspect(&self, bytes: &[u8]) -> Result<ArtworkFacts, InspectFailure>;
}

/// Content-addressed file storage: `<sha256>.<extension>`.
pub(crate) trait AssetStore {
    /// Stores `bytes` and returns their lowercase hex SHA-256. Storing the
    /// same content twice keeps one file.
    fn put(&self, bytes: &[u8], extension: &str) -> Result<String, String>;
    /// The bytes stored under `sha256`.
    fn read(&self, sha256: &str, extension: &str) -> Result<Vec<u8>, String>;
    /// Deletes the stored files whose `<sha256>.<extension>` name is not in
    /// `keep`, and leftover partial files; returns how many went.
    fn remove_except(&self, keep: &BTreeSet<String>) -> Result<u32, String>;
}

/// An `artwork_artworks` row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ArtworkRecord {
    pub(crate) wristband_id: String,
    pub(crate) sha256: String,
    pub(crate) file_name: String,
    pub(crate) byte_size: u32,
    pub(crate) kind: ArtworkKind,
    pub(crate) fit: Placement,
    /// A PDF's trim box (0 for images).
    pub(crate) trim_width_mm: f64,
    pub(crate) trim_height_mm: f64,
    /// An image's pixels.
    pub(crate) width_px: Option<u32>,
    pub(crate) height_px: Option<u32>,
    pub(crate) imported_at_ms: i64,
}

/// Persistence of one artwork per wristband.
pub(crate) trait ArtworkRepository {
    /// Inserts, or replaces the wristband's existing row.
    fn upsert(&self, record: &ArtworkRecord) -> Result<(), String>;
    fn get(&self, wristband_id: &str) -> Result<Option<ArtworkRecord>, String>;
    /// Deletes the row if there is one.
    fn delete(&self, wristband_id: &str) -> Result<(), String>;
    /// Every stored file any row refers to: `(sha256, kind)`.
    fn files(&self) -> Result<Vec<(String, ArtworkKind)>, String>;
}
