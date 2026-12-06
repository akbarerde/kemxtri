//! Imposed sheets: 455 × 315 mm pages with the reference frame, the
//! "PAGE. n" labels at both top corners and up to 30 wristbands. Where each
//! wristband goes is the caller's (the `merge` module's slot rule).

use pdf_writer::Ref;

use crate::element::{ElementShape, PathOp};
use crate::error::EngineError;
use crate::pdf::{DocumentWriter, SlotTransform, pt};
use crate::text::{Font, FontFace};
use crate::wristband::{WristbandScene, fill_shapes};

pub const SHEET_WIDTH: f64 = 455.0;
pub const SHEET_HEIGHT: f64 = 315.0;

/// "PAGE. n": Geist Bold 8 pt, baseline 4.588 mm from the top; the left
/// label's ink starts at x 2.5 and the right label's ends at x 452.5.
const LABEL_SIZE_PT: f64 = 8.0;
const LABEL_BASELINE: f64 = 4.588;
const LABEL_LEFT: f64 = 2.5;
const LABEL_RIGHT: f64 = 452.5;
/// The reference's kerning of "PAGE." (mm at 8 pt), measured on its glyph
/// boxes: the "A" sits 0.2930 mm closer to the "P", the "G" 0.1190 mm
/// closer to the "A".
const KERN_PA: f64 = -0.2930;
const KERN_AG: f64 = -0.1190;

const K100: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The "PAGE. n" label: one fill per glyph, in mm with y down, the pen
/// starting at x 0 on a baseline at y 0.
pub fn page_label_shape(page_no: u32) -> ElementShape {
    let text = format!("PAGE. {page_no}");
    let font = Font::get(FontFace::GeistBold);
    let fills = font
        .outline_fills_kerned(&text, [LABEL_SIZE_PT; 2], 0.0, 0.0, |i| match i {
            1 => KERN_PA,
            2 => KERN_AG,
            _ => 0.0,
        })
        .expect("Geist Bold has every character of the label");
    ElementShape {
        fills,
        content_panel_mm: None,
        text_width_mm: None,
        qr_module_mm: None,
    }
}

/// The leftmost and rightmost x of the ink.
fn ink_x_range(fills: &[Vec<PathOp>]) -> (f64, f64) {
    let mut range = (f64::MAX, f64::MIN);
    for op in fills.iter().flatten() {
        let x = match *op {
            PathOp::Move(x, _) | PathOp::Line(x, _) | PathOp::Cubic(_, _, _, _, x, _) => x,
            PathOp::Rect(x, _, w, _) => {
                range.1 = range.1.max(x + w);
                x
            }
            PathOp::Close => continue,
        };
        range = (range.0.min(x), range.1.max(x));
    }
    range
}

/// Builds a PDF of sheets, the frame embedded once.
pub struct SheetWriter {
    doc: DocumentWriter,
    frame: Ref,
}

impl Default for SheetWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl SheetWriter {
    pub fn new() -> SheetWriter {
        let mut doc = DocumentWriter::new();
        let frame = doc.frame_xobject(SHEET_WIDTH, SHEET_HEIGHT);
        SheetWriter { doc, frame }
    }

    /// Adds sheet "PAGE. `page_no`" with a wristband in each given slot;
    /// slots not given stay blank.
    pub fn add_sheet(
        &mut self,
        page_no: u32,
        slots: &[(SlotTransform, WristbandScene<'_>)],
    ) -> Result<(), EngineError> {
        let label = page_label_shape(page_no);
        let (ink_left, ink_right) = ink_x_range(&label.fills);
        let frame = self.frame;
        self.doc.add_page(SHEET_WIDTH, SHEET_HEIGHT, |canvas| {
            canvas.draw_form(frame);
            let page_h = canvas.page_height_pt;
            for x in [LABEL_LEFT - ink_left, LABEL_RIGHT - ink_right] {
                canvas.content.save_state();
                // Label millimetres (y down from the baseline) onto the page.
                canvas
                    .content
                    .transform([1.0, 0.0, 0.0, -1.0, pt(x), page_h - pt(LABEL_BASELINE)]);
                canvas.set_cmyk(K100);
                fill_shapes(&mut canvas.content, &label.fills);
                canvas.content.restore_state();
            }
            for (slot, scene) in slots {
                canvas.draw_wristband(scene, *slot)?;
            }
            Ok(())
        })
    }

    /// The PDF bytes.
    pub fn finish(self) -> Vec<u8> {
        self.doc.finish()
    }
}
