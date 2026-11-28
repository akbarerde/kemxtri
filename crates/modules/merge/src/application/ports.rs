//! What the use cases need from storage and the engine.

use super::dto::ElementDto;
use crate::domain::Font;

/// A stored layout: its elements and when it was saved.
pub(crate) struct LayoutRecord {
    pub(crate) elements: Vec<ElementDto>,
    pub(crate) saved_at_ms: i64,
}

/// Layout storage, one row per wristband.
pub(crate) trait LayoutRepository {
    fn get(&self, wristband_id: &str) -> Result<Option<LayoutRecord>, String>;
    fn put(&self, wristband_id: &str, record: &LayoutRecord) -> Result<(), String>;
    fn remove(&self, wristband_id: &str) -> Result<(), String>;
}

/// Font measurements the presets need.
pub(crate) trait TextMetrics {
    fn cap_height_mm(&self, font: Font, size_pt: f64) -> f64;
    fn ink_size_mm(&self, text: &str, font: Font, size_pt: f64) -> Option<[f64; 2]>;
}
