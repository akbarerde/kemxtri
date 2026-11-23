//! Monospaced text drawn as glyph outlines, so output PDFs carry no fonts.

use std::sync::OnceLock;

use pdf_writer::Content;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::assets::GEIST_MONO_BOLD;
use crate::error::EngineError;

/// A bundled monospaced font with its fixed metrics in font units.
pub struct MonoFont {
    font: FontRef<'static>,
    units_per_em: f32,
    advance: f32,
    cap_height: f32,
}

impl MonoFont {
    /// Geist Mono Bold, loaded once.
    pub fn geist_mono_bold() -> &'static MonoFont {
        static FONT: OnceLock<MonoFont> = OnceLock::new();
        FONT.get_or_init(|| MonoFont::load(GEIST_MONO_BOLD))
    }

    fn load(data: &'static [u8]) -> MonoFont {
        let font = FontRef::new(data).expect("bundled font is valid");
        let metrics = font.metrics(Size::unscaled(), LocationRef::default());
        let zero = font.charmap().map('0').expect("bundled font maps '0'");
        let advance = font
            .glyph_metrics(Size::unscaled(), LocationRef::default())
            .advance_width(zero)
            .expect("bundled font has advances");
        MonoFont {
            units_per_em: f32::from(metrics.units_per_em),
            advance,
            cap_height: metrics.cap_height.expect("bundled font has a cap height"),
            font,
        }
    }

    pub fn units_per_em(&self) -> f32 {
        self.units_per_em
    }

    /// Advance width of every glyph.
    pub fn advance_units(&self) -> f32 {
        self.advance
    }

    pub fn cap_height_units(&self) -> f32 {
        self.cap_height
    }

    /// Checks that `text` is non-empty, has at most `max` characters, and
    /// that the font can draw every one of them.
    pub fn check(&self, text: &str, max: usize) -> Result<(), EngineError> {
        let len = text.chars().count();
        if len == 0 {
            return Err(EngineError::EmptyText);
        }
        if len > max {
            return Err(EngineError::TextTooLong { max, len });
        }
        for ch in text.chars() {
            self.glyph(ch)?;
        }
        Ok(())
    }

    /// Fills `text` as outlines. `matrix` maps font units of the run, with
    /// the origin at the first glyph's origin on the baseline, to the
    /// content's user space. One `q cm … f Q` per glyph.
    // Used by the wristband composer (next step of M2).
    #[allow(dead_code)]
    pub(crate) fn fill_text(
        &self,
        content: &mut Content,
        text: &str,
        matrix: [f32; 6],
    ) -> Result<(), EngineError> {
        let outlines = self.font.outline_glyphs();
        let [a, b, c, d, e, f] = matrix;
        for (i, ch) in text.chars().enumerate() {
            let glyph = outlines
                .get(self.glyph(ch)?)
                .ok_or(EngineError::UnsupportedCharacter(ch))?;
            let x = i as f32 * self.advance;
            content.save_state();
            content.transform([a, b, c, d, e + a * x, f + b * x]);
            glyph
                .draw(
                    DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                    &mut ContentPen::new(content),
                )
                .map_err(|e| EngineError::Write(e.to_string()))?;
            content.fill_nonzero();
            content.restore_state();
        }
        Ok(())
    }

    fn glyph(&self, ch: char) -> Result<GlyphId, EngineError> {
        self.font
            .charmap()
            .map(ch)
            .filter(|gid| gid.to_u32() != 0)
            .ok_or(EngineError::UnsupportedCharacter(ch))
    }
}

/// Writes outline segments to a content stream; quadratics become cubics.
#[allow(dead_code)]
struct ContentPen<'a> {
    content: &'a mut Content,
    last: (f32, f32),
}

impl<'a> ContentPen<'a> {
    #[allow(dead_code)]
    fn new(content: &'a mut Content) -> Self {
        Self {
            content,
            last: (0.0, 0.0),
        }
    }
}

impl OutlinePen for ContentPen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.content.move_to(x, y);
        self.last = (x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.content.line_to(x, y);
        self.last = (x, y);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (x0, y0) = self.last;
        self.content.cubic_to(
            x0 + 2.0 / 3.0 * (cx - x0),
            y0 + 2.0 / 3.0 * (cy - y0),
            x + 2.0 / 3.0 * (cx - x),
            y + 2.0 / 3.0 * (cy - y),
            x,
            y,
        );
        self.last = (x, y);
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.content.cubic_to(cx0, cy0, cx1, cy1, x, y);
        self.last = (x, y);
    }

    fn close(&mut self) {
        self.content.close_path();
    }
}
