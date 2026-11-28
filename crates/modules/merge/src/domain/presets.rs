//! The standard QR, sequential number and static text placements.

use super::element::PANEL_INSET_MM;
use super::{Align, Color, Element, Font, Kind, Panel, QrCaption, TextFit};

/// Which end of the artwork carries the security-cut closure tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecurityCut {
    Left,
    Right,
}

const BAND_HEIGHT: f64 = 20.0;

const QR_PANEL_WIDTH: f64 = 18.0;
const QR_SYMBOL_OFFSET: f64 = PANEL_INSET_MM;
const QR_SYMBOL_SIZE: f64 = 16.0;
/// Geist Mono Bold 5 pt, centred by advance width on x, baseline y.
const QR_TEXT_SIZE_PT: f64 = 5.0;
const QR_TEXT_CENTER_X: f64 = 9.0279;
const QR_TEXT_BASELINE: f64 = 18.9943;
/// The code text's box: as wide as the symbol, 2 mm high.
const QR_TEXT_BOX: (f64, f64) = (16.0, 2.0);

pub(crate) const TEXT_SIZE_PT: f64 = 6.0;

fn qr_panel_x(cut: SecurityCut) -> f64 {
    match cut {
        SecurityCut::Left => 25.0,
        SecurityCut::Right => 182.0,
    }
}

pub(crate) fn number_center_x(cut: SecurityCut, with_qr: bool) -> f64 {
    match (cut, with_qr) {
        (SecurityCut::Left, true) => 222.5,
        (SecurityCut::Left, false) => 27.5,
        (SecurityCut::Right, true) => 2.5,
        (SecurityCut::Right, false) => 197.5,
    }
}

/// The QR and UID share one element and background.
pub(crate) fn qr_panel(cut: SecurityCut, column: &str, cap5_mm: f64, id: String) -> Element {
    let (text_w, text_h) = QR_TEXT_BOX;
    Element {
        id,
        column: column.to_owned(),
        x: qr_panel_x(cut) + QR_SYMBOL_OFFSET,
        y: QR_SYMBOL_OFFSET,
        width: QR_SYMBOL_SIZE,
        height: QR_SYMBOL_SIZE,
        rotation: 0.0,
        color: Color::K100,
        panel: Some(Panel {
            hidden: false,
            color: Color::default(),
            offset_x: -QR_SYMBOL_OFFSET,
            offset_y: -QR_SYMBOL_OFFSET,
            width: QR_PANEL_WIDTH,
            height: BAND_HEIGHT,
        }),
        kind: Kind::Qr {
            caption: Some(QrCaption {
                x: (QR_TEXT_CENTER_X - text_w / 2.0 - QR_SYMBOL_OFFSET) / QR_SYMBOL_SIZE,
                y: (QR_TEXT_BASELINE - cap5_mm / 2.0 - text_h / 2.0 - QR_SYMBOL_OFFSET)
                    / QR_SYMBOL_SIZE,
                width: text_w / QR_SYMBOL_SIZE,
                height: text_h / QR_SYMBOL_SIZE,
                size_pt: QR_TEXT_SIZE_PT / QR_SYMBOL_SIZE,
                font: Font::GeistMonoBold,
                align: Align::Center,
            }),
        },
        group: None,
    }
}

/// Fold the older QR preset's two adjacent objects into one, keeping the
/// caption's position and style. Other groups keep their stacking and ink.
pub(crate) fn combine_legacy_qr(elements: Vec<Element>) -> Vec<Element> {
    let mut group_counts = std::collections::HashMap::new();
    for element in &elements {
        if let Some(group) = &element.group {
            *group_counts.entry(group.clone()).or_insert(0) += 1;
        }
    }
    let mut input = elements.into_iter().peekable();
    let mut output = Vec::new();
    while let Some(mut qr) = input.next() {
        if let Some(group) = &qr.group
            && group_counts[group] == 2
            && matches!(qr.kind, Kind::Qr { caption: None })
            && let Some(label) = input.peek()
            && label.group.as_ref() == Some(group)
            && let Some(caption) = legacy_caption(&qr, label)
        {
            qr.kind = Kind::Qr {
                caption: Some(caption),
            };
            qr.group = None;
            input.next();
        }
        output.push(qr);
    }
    output
}

fn legacy_caption(qr: &Element, text: &Element) -> Option<QrCaption> {
    let Kind::Text {
        font,
        size_pt,
        align,
        fit: None,
    } = text.kind
    else {
        return None;
    };
    if !text.column.trim().eq_ignore_ascii_case(qr.column.trim())
        || text.color != qr.color
        || text.rotation != qr.rotation
        || text.panel.is_some_and(|panel| !panel.hidden)
    {
        return None;
    }
    let (sin, cos) = qr.rotation.to_radians().sin_cos();
    let dx = text.x + text.width / 2.0 - (qr.x + qr.width / 2.0);
    let dy = text.y + text.height / 2.0 - (qr.y + qr.height / 2.0);
    let x = (dx * cos - dy * sin + (qr.width - text.width) / 2.0) / qr.width;
    let y = (dx * sin + dy * cos + (qr.height - text.height) / 2.0) / qr.width;
    let width = text.width / qr.width;
    let height = text.height / qr.width;
    if !(0.95..=1.35).contains(&y)
        || (x + width / 2.0 - 0.5).abs() > 0.2
        || !(0.01..=2.0).contains(&width)
        || !(0.01..=0.5).contains(&height)
    {
        return None;
    }
    Some(QrCaption {
        x,
        y,
        width,
        height,
        size_pt: size_pt / qr.width,
        font,
        align,
    })
}

/// Static and sequential text share the same point size and padded background.
pub(crate) fn text_panel(
    column: &str,
    id: String,
    ink_mm: [f64; 2],
    center_x: f64,
    rotation: f64,
) -> Element {
    let w = ink_mm[0].clamp(1.0, 225.0);
    let h = ink_mm[1].clamp(1.0, 40.0);
    Element {
        id,
        column: column.to_owned(),
        x: center_x - w / 2.0,
        y: (BAND_HEIGHT - h) / 2.0,
        width: w,
        height: h,
        rotation,
        color: Color::K100,
        panel: Some(Panel {
            hidden: false,
            color: Color::default(),
            offset_x: -PANEL_INSET_MM,
            offset_y: -PANEL_INSET_MM,
            width: w + 2.0 * PANEL_INSET_MM,
            height: h + 2.0 * PANEL_INSET_MM,
        }),
        kind: Kind::Text {
            font: Font::GeistMonoBold,
            size_pt: TEXT_SIZE_PT,
            align: Align::Center,
            fit: Some(TextFit::Content),
        },
        group: None,
    }
}
