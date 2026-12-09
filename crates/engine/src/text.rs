//! The bundled fonts as glyph outlines. Layout uses no kerning and draws
//! filled paths, so a PDF never depends on fonts.

use std::sync::OnceLock;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::assets::{GEIST_BOLD, GEIST_MONO_BOLD};
use crate::element::PathOp;
use crate::error::EngineError;

/// Millimetres per point.
const MM_PER_PT: f64 = 25.4 / 72.0;

/// A bundled typeface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontFace {
    GeistMonoBold,
    GeistBold,
}

/// A bundled font, parsed once.
pub struct Font {
    font: FontRef<'static>,
    units_per_em: f64,
    cap_height: f64,
}

impl Font {
    /// The font of `face`.
    pub fn get(face: FontFace) -> &'static Font {
        static MONO: OnceLock<Font> = OnceLock::new();
        static BOLD: OnceLock<Font> = OnceLock::new();
        match face {
            FontFace::GeistMonoBold => MONO.get_or_init(|| Font::load(GEIST_MONO_BOLD)),
            FontFace::GeistBold => BOLD.get_or_init(|| Font::load(GEIST_BOLD)),
        }
    }

    fn load(data: &'static [u8]) -> Font {
        let font = FontRef::new(data).expect("bundled font is valid");
        let metrics = font.metrics(Size::unscaled(), LocationRef::default());
        Font {
            units_per_em: f64::from(metrics.units_per_em),
            cap_height: f64::from(metrics.cap_height.expect("bundled font has a cap height")),
            font,
        }
    }

    /// Millimetres per font unit at `size_pt`.
    fn scale_mm(&self, size_pt: f64) -> f64 {
        size_pt * MM_PER_PT / self.units_per_em
    }

    /// The cap height at `size_pt`, in mm.
    pub fn cap_height_mm(&self, size_pt: f64) -> f64 {
        self.cap_height * self.scale_mm(size_pt)
    }

    /// The sum of the advance widths of `text` at `size_pt`, in mm.
    pub fn text_width_mm(&self, text: &str, size_pt: f64) -> Result<f64, EngineError> {
        if text.is_empty() {
            return Err(EngineError::EmptyText);
        }
        let metrics = self
            .font
            .glyph_metrics(Size::unscaled(), LocationRef::default());
        let mut units = 0.0;
        for ch in text.chars() {
            units += f64::from(metrics.advance_width(self.glyph(ch)?).unwrap_or(0.0));
        }
        Ok(units * self.scale_mm(size_pt))
    }

    /// Advance width and optional ink bounds [left, bottom, right, top] in mm.
    /// Coordinates are relative to the first glyph's origin, y up.
    pub fn text_metrics_mm(
        &self,
        text: &str,
        size_pt: f64,
    ) -> Result<(f64, Option<[f64; 4]>), EngineError> {
        if text.is_empty() {
            return Err(EngineError::EmptyText);
        }
        let metrics = self
            .font
            .glyph_metrics(Size::unscaled(), LocationRef::default());
        let mut advance = 0.0;
        let mut bounds: Option<[f64; 4]> = None;
        for ch in text.chars() {
            let glyph = self.glyph(ch)?;
            if let Some(b) = metrics.bounds(glyph)
                && b.x_min < b.x_max
                && b.y_min < b.y_max
            {
                let left = advance + f64::from(b.x_min);
                let right = advance + f64::from(b.x_max);
                let bottom = f64::from(b.y_min);
                let top = f64::from(b.y_max);
                bounds = Some(match bounds {
                    Some([l, b, r, t]) => [l.min(left), b.min(bottom), r.max(right), t.max(top)],
                    None => [left, bottom, right, top],
                });
            }
            advance += f64::from(metrics.advance_width(glyph).unwrap_or(0.0));
        }
        let scale = self.scale_mm(size_pt);
        Ok((advance * scale, bounds.map(|b| b.map(|v| v * scale))))
    }

    /// One filled path per glyph, in mm with y down: the first glyph's
    /// origin at `x_mm`, the baseline at `baseline_mm`.
    pub(crate) fn outline_fills(
        &self,
        text: &str,
        size_pt: [f64; 2],
        x_mm: f64,
        baseline_mm: f64,
    ) -> Result<Vec<Vec<PathOp>>, EngineError> {
        self.outline_fills_kerned(text, size_pt, x_mm, baseline_mm, |_| 0.0)
    }

    /// As [`Font::outline_fills`], moving glyph `i` (and all after it) by
    /// `kern(i)` mm.
    pub(crate) fn outline_fills_kerned(
        &self,
        text: &str,
        size_pt: [f64; 2],
        x_mm: f64,
        baseline_mm: f64,
        kern: impl Fn(usize) -> f64,
    ) -> Result<Vec<Vec<PathOp>>, EngineError> {
        let scale = size_pt.map(|size| self.scale_mm(size));
        let mut shift = 0.0;
        let metrics = self
            .font
            .glyph_metrics(Size::unscaled(), LocationRef::default());
        let outlines = self.font.outline_glyphs();
        let mut pen_units = 0.0;
        let mut fills = Vec::new();
        for (i, ch) in text.chars().enumerate() {
            let gid = self.glyph(ch)?;
            let glyph = outlines
                .get(gid)
                .ok_or(EngineError::UnsupportedCharacter(ch))?;
            shift += kern(i);
            let mut pen = MmPen {
                ops: Vec::new(),
                origin: (x_mm + shift + pen_units * scale[0], baseline_mm),
                scale,
                last: (0.0, 0.0),
            };
            glyph
                .draw(
                    DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                    &mut pen,
                )
                .map_err(|e| EngineError::Write(e.to_string()))?;
            if !pen.ops.is_empty() {
                fills.push(pen.ops);
            }
            pen_units += f64::from(metrics.advance_width(gid).unwrap_or(0.0));
        }
        Ok(fills)
    }

    fn glyph(&self, ch: char) -> Result<GlyphId, EngineError> {
        self.font
            .charmap()
            .map(ch)
            .filter(|gid| gid.to_u32() != 0)
            .ok_or(EngineError::UnsupportedCharacter(ch))
    }
}

/// Collects a glyph outline as path operations in mm (y down). Quadratic
/// curves become cubic ones.
struct MmPen {
    ops: Vec<PathOp>,
    origin: (f64, f64),
    scale: [f64; 2],
    /// The last point, in font units.
    last: (f32, f32),
}

impl MmPen {
    fn at(&self, x: f32, y: f32) -> (f64, f64) {
        (
            self.origin.0 + f64::from(x) * self.scale[0],
            self.origin.1 - f64::from(y) * self.scale[1],
        )
    }
}

impl OutlinePen for MmPen {
    fn move_to(&mut self, x: f32, y: f32) {
        let (px, py) = self.at(x, y);
        self.ops.push(PathOp::Move(px, py));
        self.last = (x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (px, py) = self.at(x, y);
        self.ops.push(PathOp::Line(px, py));
        self.last = (x, y);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (x0, y0) = self.last;
        let c1 = self.at(x0 + 2.0 / 3.0 * (cx - x0), y0 + 2.0 / 3.0 * (cy - y0));
        let c2 = self.at(x + 2.0 / 3.0 * (cx - x), y + 2.0 / 3.0 * (cy - y));
        let end = self.at(x, y);
        self.ops
            .push(PathOp::Cubic(c1.0, c1.1, c2.0, c2.1, end.0, end.1));
        self.last = (x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let c1 = self.at(cx0, cy0);
        let c2 = self.at(cx1, cy1);
        let end = self.at(x, y);
        self.ops
            .push(PathOp::Cubic(c1.0, c1.1, c2.0, c2.1, end.0, end.1));
        self.last = (x, y);
    }

    fn close(&mut self) {
        self.ops.push(PathOp::Close);
    }
}
