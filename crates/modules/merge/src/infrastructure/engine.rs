//! Hands a layout element and its row value to the print engine.

use kemxtri_engine::element::{Element, ElementContent, PanelRect, QrCaption, TextAlign};
use kemxtri_engine::text::FontFace;

use crate::application::dto::{AlignDto, ColorDto, ElementDto, ElementKindDto, FontDto};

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
        } => ElementContent::Text {
            value,
            font: font_face(*font),
            size_pt: *size_pt,
            align: text_align(*align),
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

#[cfg(test)]
mod tests {
    use kemxtri_kernel::clock::SystemClock;

    use super::*;
    use crate::{CutDto, Layouts};

    #[test]
    fn hidden_panel_keeps_geometry_without_rendering() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let mut original =
            Layouts::new(&conn, &SystemClock).number_panel_preset(CutDto::Left, false, "Number");
        let panel = original.panel.as_mut().unwrap();
        panel.offset_x_mm = -1.75;
        panel.offset_y_mm = -3.0;
        panel.width_mm = 34.25;
        panel.height_mm = 15.0;
        let mut legacy = serde_json::to_value(&original).unwrap();
        let legacy_panel = legacy["panel"].as_object_mut().unwrap();
        legacy_panel.remove("hidden");
        legacy_panel.remove("color");
        let mut element: ElementDto = serde_json::from_value(legacy).unwrap();
        assert_eq!(
            engine_element(&element, "001").panel.unwrap().cmyk,
            [0.0; 4]
        );

        element.panel.as_mut().unwrap().hidden = true;
        let saved = serde_json::to_string(&element).unwrap();
        let mut restored: ElementDto = serde_json::from_str(&saved).unwrap();
        assert!(engine_element(&restored, "001").panel.is_none());

        restored.panel.as_mut().unwrap().hidden = false;
        assert_eq!(restored.panel, original.panel);
        assert!(engine_element(&restored, "001").panel.is_some());
    }

    #[test]
    fn background_color_survives_validation_and_reaches_the_print_engine() {
        use crate::domain::{Element, validate};

        let conn = rusqlite::Connection::open_in_memory().unwrap();
        let mut dto =
            Layouts::new(&conn, &SystemClock).number_panel_preset(CutDto::Left, false, "Number");
        let cyan = ColorDto {
            c: 75.0,
            ..Default::default()
        };
        dto.panel.as_mut().unwrap().color = cyan;

        let element = Element::from(&dto);
        validate(std::slice::from_ref(&element)).unwrap();
        let json = serde_json::to_vec(&ElementDto::from(element)).unwrap();
        let restored: ElementDto = serde_json::from_slice(&json).unwrap();
        let rendered = engine_element(&restored, "001");
        assert_eq!(rendered.panel.unwrap().cmyk, [0.75, 0.0, 0.0, 0.0]);
        assert_eq!(rendered.cmyk, [0.0, 0.0, 0.0, 1.0]);

        dto.panel.as_mut().unwrap().color.c = 101.0;
        assert!(validate(&[Element::from(&dto)]).is_err());
    }
}
