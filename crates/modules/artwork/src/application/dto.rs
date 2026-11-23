//! Data shapes that cross the IPC boundary (no `i64`/`u64`: specta would
//! export them as `bigint`).

use serde::{Deserialize, Serialize};
use specta::Type;

/// The artwork imported for one wristband.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ArtworkDto {
    pub wristband_id: String,
    /// Base name of the imported file, for display.
    pub file_name: String,
    pub byte_size: u32,
    /// Lowercase hex SHA-256 of the file; also its asset file name.
    pub sha256: String,
    pub trim_width_mm: f64,
    pub trim_height_mm: f64,
    pub imported_at_ms: f64,
}
