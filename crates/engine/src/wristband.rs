//! One wristband: the artwork, then each element (its background, then
//! its ink), all clipped to 225 × 20 mm.

use pdf_writer::{Content, Name};

use crate::artwork::{Artwork, PlacedArtwork, placement};
use crate::element::{Element, ElementShape, PathOp, element_shape};
use crate::error::EngineError;
use crate::layout::{WRISTBAND_HEIGHT, WRISTBAND_WIDTH};
use crate::pdf::{Canvas, DocumentWriter, SlotTransform, pt};

/// What to draw on one wristband. Element positions come from the
/// caller's layout (the `merge` module).
#[derive(Clone, Copy, Default)]
pub struct WristbandScene<'a> {
    pub artwork: Option<PlacedArtwork<'a>>,
    /// Drawn in order, after the artwork.
    pub elements: &'a [Element<'a>],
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
/// bottom-left. Shapes every element before writing anything.
pub(crate) fn draw_wristband(
    canvas: &mut Canvas<'_>,
    scene: &WristbandScene<'_>,
    slot: SlotTransform,
) -> Result<(), EngineError> {
    let shapes = scene
        .elements
        .iter()
        .map(element_shape)
        .collect::<Result<Vec<_>, _>>()?;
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
    let c = &mut canvas.content;
    c.save_state();
    c.transform(matrix);
    // Nothing leaves the wristband: slots on a sheet touch.
    c.rect(0.0, 0.0, pt(WRISTBAND_WIDTH), pt(WRISTBAND_HEIGHT));
    c.clip_nonzero();
    c.end_path();

    if let Some((placed, name)) = artwork {
        let (sx, sy, ox, oy) = placement(&placed);
        let c = &mut canvas.content;
        c.save_state();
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

    for (element, shape) in scene.elements.iter().zip(&shapes) {
        draw_element(canvas, element, shape);
    }

    canvas.content.restore_state();
    Ok(())
}

/// Cosine and sine of a counter-clockwise rotation, exact at quarter turns.
fn cos_sin(deg: f64) -> (f64, f64) {
    let quarter = deg.rem_euclid(360.0) / 90.0;
    if quarter.fract() == 0.0 {
        return match quarter as u8 {
            0 => (1.0, 0.0),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
    }
    let rad = deg.to_radians();
    (rad.cos(), rad.sin())
}

/// Draws one element in its own frame: element-local points, y down,
/// origin at the box's top-left, turned about the box centre.
fn draw_element(canvas: &mut Canvas<'_>, element: &Element<'_>, shape: &ElementShape) {
    let (cos, sin) = cos_sin(element.rotation_deg);
    let cx = element.x_mm + element.width_mm / 2.0;
    let cy = element.y_mm + element.height_mm / 2.0;
    let c = &mut canvas.content;
    c.save_state();
    c.transform([1.0, 0.0, 0.0, 1.0, pt(cx), pt(WRISTBAND_HEIGHT - cy)]);
    c.transform([cos as f32, sin as f32, -sin as f32, cos as f32, 0.0, 0.0]);
    c.transform([1.0, 0.0, 0.0, -1.0, 0.0, 0.0]);
    c.transform([
        1.0,
        0.0,
        0.0,
        1.0,
        -pt(element.width_mm / 2.0),
        -pt(element.height_mm / 2.0),
    ]);
    if let Some(panel) = element.panel {
        let [x, y, width, height] = shape.content_panel_mm.unwrap_or([
            panel.offset_x_mm,
            panel.offset_y_mm,
            panel.width_mm,
            panel.height_mm,
        ]);
        canvas.set_cmyk(panel.cmyk);
        canvas.content.rect(pt(x), pt(y), pt(width), pt(height));
        canvas.content.fill_nonzero();
    }
    canvas.set_cmyk(element.cmyk);
    fill_shapes(&mut canvas.content, &shape.fills);
    canvas.content.restore_state();
}

/// Fills each path (millimetres, written as points in the current space).
pub(crate) fn fill_shapes(c: &mut Content, fills: &[Vec<PathOp>]) {
    for fill in fills {
        for op in fill {
            match *op {
                PathOp::Move(x, y) => {
                    c.move_to(pt(x), pt(y));
                }
                PathOp::Line(x, y) => {
                    c.line_to(pt(x), pt(y));
                }
                PathOp::Cubic(a, b, d, e, x, y) => {
                    c.cubic_to(pt(a), pt(b), pt(d), pt(e), pt(x), pt(y));
                }
                PathOp::Rect(x, y, w, h) => {
                    c.rect(pt(x), pt(y), pt(w), pt(h));
                }
                PathOp::Close => {
                    c.close_path();
                }
            }
        }
        c.fill_nonzero();
    }
}
