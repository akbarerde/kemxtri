//! One wristband: artwork, white add-on panels, QR symbol and text.

use pdf_writer::Name;

use crate::artwork::{Artwork, PlacedArtwork, placement};
use crate::error::EngineError;
use crate::layout::{
    NUMBER_PANEL_WIDTH, NUMBER_TEXT_CENTER_ACROSS, NUMBER_TEXT_CENTER_ALONG, NUMBER_TEXT_MAX,
    NUMBER_TEXT_SIZE_PT, QR_PANEL_WIDTH, QR_SYMBOL_OFFSET, QR_SYMBOL_SIZE, QR_TEXT_BASELINE,
    QR_TEXT_CENTER_X, QR_TEXT_MAX, QR_TEXT_SIZE_PT, WRISTBAND_HEIGHT, WRISTBAND_WIDTH,
};
use crate::pdf::{Canvas, DocumentWriter, SlotTransform, pt};
use crate::qr::QrSymbol;
use crate::text::MonoFont;

const WHITE: [f32; 4] = [0.0, 0.0, 0.0, 0.0];
const K100: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// What to draw on one wristband. Panel positions come from the caller's
/// placement rules (the `merge` module).
#[derive(Clone, Copy, Default)]
pub struct WristbandScene<'a> {
    pub artwork: Option<PlacedArtwork<'a>>,
    pub qr: Option<QrPanel<'a>>,
    pub number: Option<NumberPanel<'a>>,
}

/// The QR panel's left edge (mm from the wristband's left) and its code.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QrPanel<'a> {
    pub x_mm: f64,
    pub text: &'a str,
}

/// The sequential-number panel's left edge (mm) and its text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberPanel<'a> {
    pub x_mm: f64,
    pub text: &'a str,
}

/// A one-page PDF (225 × 20 mm) holding just this wristband.
pub fn render_wristband_pdf(
    scene: &WristbandScene<'_>,
    rotate_180: bool,
) -> Result<Vec<u8>, EngineError> {
    let mut writer = DocumentWriter::new();
    writer.add_page(WRISTBAND_WIDTH, WRISTBAND_HEIGHT, |canvas| {
        canvas.draw_wristband(
            scene,
            SlotTransform {
                x_mm: 0.0,
                y_mm: 0.0,
                rotate_180,
            },
        )
    })?;
    Ok(writer.finish())
}

/// Draws in wristband-local space: points, y-up, origin at the wristband's
/// bottom-left. Validates everything before writing anything.
pub(crate) fn draw_wristband(
    canvas: &mut Canvas<'_>,
    scene: &WristbandScene<'_>,
    slot: SlotTransform,
) -> Result<(), EngineError> {
    let font = MonoFont::geist_mono_bold();
    let qr = match scene.qr {
        Some(panel) => {
            check_panel(panel.x_mm, QR_PANEL_WIDTH)?;
            font.check(panel.text, QR_TEXT_MAX)?;
            Some((panel, QrSymbol::encode(panel.text)?))
        }
        None => None,
    };
    if let Some(panel) = scene.number {
        check_panel(panel.x_mm, NUMBER_PANEL_WIDTH)?;
        font.check(panel.text, NUMBER_TEXT_MAX)?;
    }
    let artwork = match scene.artwork {
        Some(placed) => Some((placed, canvas.artwork_name(placed.artwork)?)),
        None => None,
    };

    let page_h = f64::from(canvas.page_height_pt);
    let x = f64::from(pt(slot.x_mm));
    let matrix = if slot.rotate_180 {
        [
            -1.0,
            0.0,
            0.0,
            -1.0,
            pt(slot.x_mm + WRISTBAND_WIDTH),
            (page_h - f64::from(pt(slot.y_mm))) as f32,
        ]
    } else {
        [
            1.0,
            0.0,
            0.0,
            1.0,
            x as f32,
            (page_h - f64::from(pt(slot.y_mm + WRISTBAND_HEIGHT))) as f32,
        ]
    };
    canvas.content.save_state();
    canvas.content.transform(matrix);

    if let Some((placed, name)) = artwork {
        let (sx, sy, ox, oy) = placement(&placed);
        let c = &mut canvas.content;
        c.save_state();
        c.rect(0.0, 0.0, pt(WRISTBAND_WIDTH), pt(WRISTBAND_HEIGHT));
        c.clip_nonzero();
        c.end_path();
        match placed.artwork {
            Artwork::Pdf(pdf) => {
                // Trim-box coordinates onto the wristband, then the crop
                // box origin (the XObject's) onto the trim box origin.
                let (dx, dy) = pdf.trim_offset_pt;
                c.transform([sx as f32, 0.0, 0.0, sy as f32, ox as f32, oy as f32]);
                c.transform([1.0, 0.0, 0.0, 1.0, -dx as f32, -dy as f32]);
            }
            Artwork::Image(image) => {
                // The image XObject is the unit square.
                let w = f64::from(image.width_px) * sx;
                let h = f64::from(image.height_px) * sy;
                c.transform([w as f32, 0.0, 0.0, h as f32, ox as f32, oy as f32]);
            }
        }
        c.x_object(Name(name.as_bytes()));
        c.restore_state();
    }

    if let Some((panel, symbol)) = qr {
        white_panel(canvas, panel.x_mm, QR_PANEL_WIDTH);
        canvas.set_cmyk(K100);
        let n = symbol.modules();
        let module = QR_SYMBOL_SIZE / n as f64;
        let left = panel.x_mm + QR_SYMBOL_OFFSET;
        for row in 0..n {
            for col in 0..n {
                if symbol.is_dark(row, col) {
                    let top = QR_SYMBOL_OFFSET + row as f64 * module;
                    canvas.content.rect(
                        pt(left + col as f64 * module),
                        pt(WRISTBAND_HEIGHT - top - module),
                        pt(module),
                        pt(module),
                    );
                }
            }
        }
        canvas.content.fill_nonzero();

        let s = (QR_TEXT_SIZE_PT / f64::from(font.units_per_em())) as f32;
        let len = panel.text.chars().count() as f32;
        let ox = pt(panel.x_mm + QR_TEXT_CENTER_X) - len * font.advance_units() * s / 2.0;
        let oy = pt(WRISTBAND_HEIGHT - QR_TEXT_BASELINE);
        font.fill_text(&mut canvas.content, panel.text, [s, 0.0, 0.0, s, ox, oy])?;
    }

    if let Some(panel) = scene.number {
        white_panel(canvas, panel.x_mm, NUMBER_PANEL_WIDTH);
        canvas.set_cmyk(K100);
        let s = (NUMBER_TEXT_SIZE_PT / f64::from(font.units_per_em())) as f32;
        let len = panel.text.chars().count() as f32;
        let ox = pt(panel.x_mm + NUMBER_TEXT_CENTER_ACROSS) + font.cap_height_units() * s / 2.0;
        let oy =
            pt(WRISTBAND_HEIGHT - NUMBER_TEXT_CENTER_ALONG) - len * font.advance_units() * s / 2.0;
        // 90° CCW: glyph x runs up the page, glyph up points to −x.
        font.fill_text(&mut canvas.content, panel.text, [0.0, s, -s, 0.0, ox, oy])?;
    }

    canvas.content.restore_state();
    Ok(())
}

fn check_panel(x_mm: f64, width_mm: f64) -> Result<(), EngineError> {
    if (0.0..=WRISTBAND_WIDTH - width_mm).contains(&x_mm) {
        Ok(())
    } else {
        Err(EngineError::PanelOutOfBounds { x_mm })
    }
}

fn white_panel(canvas: &mut Canvas<'_>, x_mm: f64, width_mm: f64) {
    canvas.set_cmyk(WHITE);
    canvas
        .content
        .rect(pt(x_mm), 0.0, pt(width_mm), pt(WRISTBAND_HEIGHT));
    canvas.content.fill_nonzero();
}
