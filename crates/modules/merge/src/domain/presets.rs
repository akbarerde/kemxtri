//! The standard presets, measured from the reference samples (the earlier
//! spec's "Add-on placement"): the QR panel (white 18 × 20, a 16 mm QR at
//! (1, 1), the code under it) and the number panel (white 5 × 20, the text
//! rotated 90°). Positions are the panel's left edge.

use super::{Align, Color, Element, Font, Kind, Panel, QrCaption};

/// Which end of the artwork carries the security-cut closure tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecurityCut {
    Left,
    Right,
}

const BAND_HEIGHT: f64 = 20.0;

const QR_PANEL_WIDTH: f64 = 18.0;
const QR_SYMBOL_OFFSET: f64 = 1.0;
const QR_SYMBOL_SIZE: f64 = 16.0;
/// Geist Mono Bold 5 pt, centred by advance width on x, baseline y.
const QR_TEXT_SIZE_PT: f64 = 5.0;
const QR_TEXT_CENTER_X: f64 = 9.0279;
const QR_TEXT_BASELINE: f64 = 18.9943;
/// The code text's box: as wide as the symbol, 2 mm high.
const QR_TEXT_BOX: (f64, f64) = (16.0, 2.0);

const NUMBER_PANEL_WIDTH: f64 = 5.0;
/// Geist Mono Bold 7 pt, rotated 90° (reads bottom to top), centred along
/// the panel by advance width and across it by cap height.
const NUMBER_TEXT_SIZE_PT: f64 = 7.0;
const NUMBER_TEXT_CENTER_ALONG: f64 = 10.0;
/// The number's box before rotation: 17 mm along (11 characters fit), the
/// panel's 5 mm across.
const NUMBER_TEXT_BOX: (f64, f64) = (17.0, 5.0);

fn qr_panel_x(cut: SecurityCut) -> f64 {
    match cut {
        SecurityCut::Left => 25.0,
        SecurityCut::Right => 182.0,
    }
}

fn number_panel_x(cut: SecurityCut, with_qr: bool) -> f64 {
    match (cut, with_qr) {
        (SecurityCut::Left, true) => 220.0,
        (SecurityCut::Left, false) => 25.0,
        (SecurityCut::Right, true) => 0.0,
        (SecurityCut::Right, false) => 195.0,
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
        } else if matches!(qr.kind, Kind::Text { .. })
            && (qr.rotation - 90.0).abs() < 1e-4
            && ((qr.y + qr.height / 2.0) - 9.9650).abs() < 1e-3
            && let Some(panel) = &mut qr.panel
            && (panel.offset_x - ((qr.width - panel.width) / 2.0 - 0.035)).abs() < 1e-3
        {
            qr.y = 10.0 - qr.height / 2.0;
            panel.offset_x = (qr.width - panel.width) / 2.0;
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

/// The number text with its white panel, bound to `column`. With a QR the
/// number moves to the far end of the wristband.
pub(crate) fn number_panel(cut: SecurityCut, with_qr: bool, column: &str, id: String) -> Element {
    let p = number_panel_x(cut, with_qr);
    let (w, h) = NUMBER_TEXT_BOX;
    // The box centre sits on the text centre; turned 90° counter-clockwise,
    // the box's x runs up the wristband and its y runs right.
    let (cx, cy) = (p + NUMBER_PANEL_WIDTH / 2.0, NUMBER_TEXT_CENTER_ALONG);
    Element {
        id,
        column: column.to_owned(),
        x: cx - w / 2.0,
        y: cy - h / 2.0,
        width: w,
        height: h,
        rotation: 90.0,
        color: Color::K100,
        // The panel spans the wristband's full height (0 to 20 mm) and
        // the 5 mm panel width, in the element's frame.
        panel: Some(Panel {
            hidden: false,
            color: Color::default(),
            offset_x: w / 2.0 - (BAND_HEIGHT - cy),
            offset_y: h / 2.0 - NUMBER_PANEL_WIDTH / 2.0,
            width: BAND_HEIGHT,
            height: NUMBER_PANEL_WIDTH,
        }),
        kind: Kind::Text {
            font: Font::GeistMonoBold,
            size_pt: NUMBER_TEXT_SIZE_PT,
            align: Align::Center,
        },
        group: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_qr_pair_keeps_caption_position_and_counts_as_one() {
        let preset = qr_panel(SecurityCut::Left, "UID", 1.25, "qr".into());
        let Kind::Qr {
            caption: Some(caption),
        } = preset.kind
        else {
            panic!("preset must include a caption");
        };
        let mut qr = preset.clone();
        qr.kind = Kind::Qr { caption: None };
        qr.group = Some("old-preset".into());
        let mut label = Element {
            id: "label".into(),
            x: qr.x + caption.x * qr.width,
            y: qr.y + caption.y * qr.width,
            width: caption.width * qr.width,
            height: caption.height * qr.width,
            panel: None,
            kind: Kind::Text {
                font: caption.font,
                size_pt: caption.size_pt * qr.width,
                align: caption.align,
            },
            ..qr.clone()
        };
        let combined = combine_legacy_qr(vec![qr.clone(), label.clone()]);
        assert_eq!(combined.len(), 1);
        assert_eq!(combined[0].id, preset.id);
        assert!(combined[0].group.is_none());
        let Kind::Qr {
            caption: Some(upgraded),
        } = combined[0].kind
        else {
            panic!("caption missing after conversion");
        };
        assert!((upgraded.x - caption.x).abs() < 1e-9);
        assert!((upgraded.y - caption.y).abs() < 1e-9);
        assert_eq!(upgraded.font, caption.font);
        assert_eq!(upgraded.size_pt, caption.size_pt);
        super::super::validate(&combined).unwrap();

        label.column = "Other".into();
        assert_eq!(combine_legacy_qr(vec![qr, label]).len(), 2);
    }
}
