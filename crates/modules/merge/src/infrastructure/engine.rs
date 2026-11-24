//! Hands a layout element and its row value to the print engine.

use kemxtri_engine::element::{Element, ElementContent, PanelRect, TextAlign};
use kemxtri_engine::text::FontFace;

use crate::application::dto::{AlignDto, ElementDto, ElementKindDto, FontDto};

/// The engine element for `element` showing `value`. Colors become 0–1.
pub fn engine_element<'a>(element: &ElementDto, value: &'a str) -> Element<'a> {
    let content = match &element.kind {
        ElementKindDto::Text {
            font,
            size_pt,
            align,
        } => ElementContent::Text {
            value,
            font: match font {
                FontDto::GeistMonoBold => FontFace::GeistMonoBold,
                FontDto::GeistBold => FontFace::GeistBold,
            },
            size_pt: *size_pt,
            align: match align {
                AlignDto::Left => TextAlign::Left,
                AlignDto::Center => TextAlign::Center,
                AlignDto::Right => TextAlign::Right,
            },
        },
        ElementKindDto::Qr => ElementContent::Qr { value },
    };
    let c = element.color;
    Element {
        content,
        x_mm: element.x_mm,
        y_mm: element.y_mm,
        width_mm: element.width_mm,
        height_mm: element.height_mm,
        rotation_deg: element.rotation_deg,
        cmyk: [c.c, c.m, c.y, c.k].map(|v| (v / 100.0) as f32),
        panel: element.panel.as_ref().map(|p| PanelRect {
            offset_x_mm: p.offset_x_mm,
            offset_y_mm: p.offset_y_mm,
            width_mm: p.width_mm,
            height_mm: p.height_mm,
        }),
    }
}
