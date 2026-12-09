//! [`TextMetrics`] from the engine's bundled fonts.

use kemxtri_engine::text::{Font as EngineFont, FontFace};

use crate::application::ports::TextMetrics;
use crate::domain::Font;

pub(crate) struct EngineMetrics;

impl TextMetrics for EngineMetrics {
    fn cap_height_mm(&self, font: Font, size_pt: f64) -> f64 {
        EngineFont::get(face(font)).cap_height_mm(size_pt)
    }

    fn ink_size_mm(&self, text: &str, font: Font, size_pt: f64) -> Option<[f64; 2]> {
        let [left, bottom, right, top] = EngineFont::get(face(font))
            .text_metrics_mm(text, size_pt)
            .ok()?
            .1?;
        Some([right - left, top - bottom])
    }
}

pub(crate) fn face(font: Font) -> FontFace {
    match font {
        Font::GeistMonoBold => FontFace::GeistMonoBold,
        Font::GeistBold => FontFace::GeistBold,
    }
}
