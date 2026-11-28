//! Hands a layout element and its row value to the print engine.

use kemxtri_engine::element::{Element, ElementContent, PanelRect, QrCaption, TextAlign, TextFit};
use kemxtri_engine::text::FontFace;

use crate::application::dto::{
    AlignDto, ColorDto, ElementDto, ElementKindDto, FontDto, TextFitDto,
};
use crate::domain::PANEL_INSET_MM;

fn cmyk(c: ColorDto) -> [f32; 4] {
    [c.c, c.m, c.y, c.k].map(|v| (v / 100.0) as f32)
}

fn font_face(font: FontDto) -> FontFace {
    match font {
        FontDto::GeistMonoBold => FontFace::GeistMonoBold,
        FontDto::GeistBold => FontFace::GeistBold,
    }
}

fn text_align(align: AlignDto) -> TextAlign {
    match align {
        AlignDto::Left => TextAlign::Left,
        AlignDto::Center => TextAlign::Center,
        AlignDto::Right => TextAlign::Right,
    }
}

/// The engine element for `element` showing `value`. Colors become 0–1.
pub fn engine_element<'a>(element: &ElementDto, value: &'a str) -> Element<'a> {
    let content = match &element.kind {
        ElementKindDto::Text {
            font,
            size_pt,
            align,
            fit,
        } => ElementContent::Text {
            value,
            font: font_face(*font),
            size_pt: *size_pt,
            align: text_align(*align),
            fit: match fit {
                None => TextFit::Advance,
                Some(TextFitDto::Content) => TextFit::Content {
                    inset_mm: PANEL_INSET_MM,
                },
                Some(TextFitDto::FillPanel)
                    if element.panel.as_ref().is_some_and(|p| !p.hidden) =>
                {
                    TextFit::LegacyStretch
                }
                Some(TextFitDto::Panel | TextFitDto::FillPanel) => TextFit::Panel,
            },
        },
        ElementKindDto::Qr { caption } => ElementContent::Qr {
            value,
            caption: caption.map(|c| QrCaption {
                x_mm: c.x * element.width_mm,
                y_mm: c.y * element.width_mm,
                width_mm: c.width * element.width_mm,
                height_mm: c.height * element.width_mm,
                size_pt: c.size_pt * element.width_mm,
                font: font_face(c.font),
                align: text_align(c.align),
            }),
        },
    };
    Element {
        content,
        x_mm: element.x_mm,
        y_mm: element.y_mm,
        width_mm: element.width_mm,
        height_mm: element.height_mm,
        rotation_deg: element.rotation_deg,
        cmyk: cmyk(element.color),
        panel: element
            .panel
            .as_ref()
            .filter(|p| !p.hidden)
            .map(|p| PanelRect {
                cmyk: cmyk(p.color),
                offset_x_mm: p.offset_x_mm,
                offset_y_mm: p.offset_y_mm,
                width_mm: p.width_mm,
                height_mm: p.height_mm,
            }),
    }
}
