//! Canvas elements: a text or a QR code in a box, with a rotation, a CMYK
//! color and an optional white panel. [`element_shape`] turns an element
//! and its value into filled paths in element-local millimetres; the PDF
//! writer draws exactly those paths and the canvas shows them as SVG.

use std::fmt::Write as _;

use crate::error::EngineError;
use crate::qr::QrSymbol;
use crate::text::{Font, FontFace};

/// Where text sits across its box width (by advance widths).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// What an element shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElementContent<'a> {
    /// Text whose cap height is centred in the box height.
    Text {
        value: &'a str,
        font: FontFace,
        size_pt: f64,
        align: TextAlign,
    },
    /// A QR symbol (level Q) filling the box, with no quiet zone.
    Qr { value: &'a str },
}

/// A white knock-out rectangle behind an element, relative to the box's
/// top-left in the element's own (rotated) frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelRect {
    pub offset_x_mm: f64,
    pub offset_y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

/// One element on the wristband. `x_mm`, `y_mm` is the unrotated box's
/// top-left (wristband millimetres, y down); `rotation_deg` turns it
/// counter-clockwise about the box centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Element<'a> {
    pub content: ElementContent<'a>,
    pub x_mm: f64,
    pub y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
    pub rotation_deg: f64,
    /// C, M, Y, K from 0 to 1.
    pub cmyk: [f32; 4],
    pub panel: Option<PanelRect>,
}

/// A path step in element-local millimetres (y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathOp {
    Move(f64, f64),
    Line(f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    /// x, y (top-left), width, height.
    Rect(f64, f64, f64, f64),
    Close,
}

/// An element's ink: one filled path per glyph, or one for all QR modules.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementShape {
    pub fills: Vec<Vec<PathOp>>,
    /// Text: the advance width of the value.
    pub text_width_mm: Option<f64>,
    /// QR: the size of one module.
    pub qr_module_mm: Option<f64>,
}

impl ElementShape {
    /// The ink as SVG path data (element-local mm, 4 decimals).
    pub fn svg_path(&self) -> String {
        let mut d = String::new();
        let n = |v: f64| {
            let s = format!("{v:.4}");
            let s = s.trim_end_matches('0').trim_end_matches('.');
            if s == "-0" {
                "0".to_owned()
            } else {
                s.to_owned()
            }
        };
        for op in self.fills.iter().flatten() {
            let _ = match *op {
                PathOp::Move(x, y) => write!(d, "M{} {}", n(x), n(y)),
                PathOp::Line(x, y) => write!(d, "L{} {}", n(x), n(y)),
                PathOp::Cubic(a, b, c, e, x, y) => {
                    write!(d, "C{} {} {} {} {} {}", n(a), n(b), n(c), n(e), n(x), n(y))
                }
                PathOp::Rect(x, y, w, h) => {
                    write!(d, "M{} {}H{}V{}H{}Z", n(x), n(y), n(x + w), n(y + h), n(x))
                }
                PathOp::Close => write!(d, "Z"),
            };
        }
        d
    }
}

/// The ink of `element` for its value. Fails on an empty value, a
/// character the font lacks, or a value no QR version can hold.
pub fn element_shape(element: &Element<'_>) -> Result<ElementShape, EngineError> {
    match element.content {
        ElementContent::Text {
            value,
            font,
            size_pt,
            align,
        } => {
            let font = Font::get(font);
            let width = font.text_width_mm(value, size_pt)?;
            let x = match align {
                TextAlign::Left => 0.0,
                TextAlign::Center => (element.width_mm - width) / 2.0,
                TextAlign::Right => element.width_mm - width,
            };
            let baseline = element.height_mm / 2.0 + font.cap_height_mm(size_pt) / 2.0;
            Ok(ElementShape {
                fills: font.outline_fills(value, size_pt, x, baseline)?,
                text_width_mm: Some(width),
                qr_module_mm: None,
            })
        }
        ElementContent::Qr { value } => {
            if value.is_empty() {
                return Err(EngineError::EmptyText);
            }
            let symbol = QrSymbol::encode(value)?;
            let n = symbol.modules();
            let module = element.width_mm / n as f64;
            let mut rects = Vec::new();
            for row in 0..n {
                for col in 0..n {
                    if symbol.is_dark(row, col) {
                        rects.push(PathOp::Rect(
                            col as f64 * module,
                            row as f64 * module,
                            module,
                            module,
                        ));
                    }
                }
            }
            Ok(ElementShape {
                fills: vec![rects],
                text_width_mm: None,
                qr_module_mm: Some(module),
            })
        }
    }
}
