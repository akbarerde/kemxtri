//! Data shapes that cross the IPC boundary.

use serde::{Deserialize, Serialize};
use specta::Type;

/// What an artwork file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ArtworkKindDto {
    Pdf,
    Png,
    Jpeg,
}

/// How the artwork goes on the 225 × 20 mm wristband.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ArtworkFitDto {
    /// Already 225 × 20 mm (an image: those proportions within 1%).
    Exact,
    /// Scaled to cover the wristband, centred, the overflow cut.
    Fill,
    /// Scaled so all of it shows, centred, white around it.
    Fit,
}

/// A file before it is imported, for choosing its fit.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkFileDto {
    /// Base name of the file, for display.
    pub file_name: String,
    pub kind: ArtworkKindDto,
    /// Whether it is already 225 × 20 mm (no fit needed).
    pub exact: bool,
    /// A PDF's trim box.
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    /// An image's pixels.
    pub width_px: Option<u32>,
    pub height_px: Option<u32>,
}

/// The artwork imported for one wristband.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkDto {
    pub wristband_id: String,
    /// Base name of the imported file, for display.
    pub file_name: String,
    pub byte_size: u32,
    /// Lowercase hex SHA-256 of the file; also its asset file name.
    pub sha256: String,
    pub kind: ArtworkKindDto,
    pub fit: ArtworkFitDto,
    /// A PDF's trim box.
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    /// An image's pixels.
    pub width_px: Option<u32>,
    pub height_px: Option<u32>,
    pub imported_at_ms: f64,
}
