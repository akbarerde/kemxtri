//! PDF → PNG for previews. The preview is a raster of the very PDF that
//! export writes, so screen and print agree.

use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{RenderCache, RenderSettings};

use crate::error::EngineError;
use crate::inspect::load;

/// A rendered page.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedPng {
    pub png: Vec<u8>,
    pub width_px: u32,
    pub height_px: u32,
}

/// Turns a PDF page into a PNG `width_px` wide (height follows the page's
/// aspect ratio).
pub trait Rasterizer {
    fn render_png(
        &self,
        pdf: &[u8],
        page_index: usize,
        width_px: u32,
    ) -> Result<RenderedPng, EngineError>;
}

/// [`Rasterizer`] backed by `hayro`, on a white background.
#[derive(Debug, Clone, Copy, Default)]
pub struct HayroRasterizer;

impl Rasterizer for HayroRasterizer {
    fn render_png(
        &self,
        pdf: &[u8],
        page_index: usize,
        width_px: u32,
    ) -> Result<RenderedPng, EngineError> {
        let document = load(Arc::new(pdf.to_vec()))?;
        let pages = document.pages();
        let page = pages.get(page_index).ok_or(EngineError::NoPages)?;
        let (width_pt, height_pt) = page.render_dimensions();
        let scale = width_px as f32 / width_pt;
        let height_px = (height_pt * scale).round() as u32;
        let to_u16 = |v: u32| {
            u16::try_from(v)
                .ok()
                .filter(|v| *v > 0)
                .ok_or_else(|| EngineError::Raster(format!("{v} px is out of range")))
        };
        let settings = RenderSettings {
            x_scale: scale,
            y_scale: scale,
            width: Some(to_u16(width_px)?),
            height: Some(to_u16(height_px)?),
            bg_color: WHITE,
        };
        let pixmap = hayro::render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &settings,
        );
        let png = pixmap
            .into_png()
            .map_err(|e| EngineError::Raster(e.to_string()))?;
        Ok(RenderedPng {
            png,
            width_px,
            height_px,
        })
    }
}
