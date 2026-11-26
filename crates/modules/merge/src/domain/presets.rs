//! The standard presets, measured from the reference samples (the earlier
//! spec's "Add-on placement"): the QR panel (white 18 × 20, a 16 mm QR at
//! (1, 1), the code under it) and the number panel (white 5 × 20, the text
//! rotated 90°). Positions are the panel's left edge.

use super::{Align, Color, Element, Font, Kind, Panel};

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
const NUMBER_TEXT_CENTER_ALONG: f64 = 9.9650;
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

/// The QR element (with the white panel) and its code text, both bound to
/// `column` and grouped, so the editor moves them as one. `cap5_mm` is
/// Geist Mono Bold's cap height at 5 pt. `ids`: the QR, the text, the group.
pub(crate) fn qr_panel(
    cut: SecurityCut,
    column: &str,
    cap5_mm: f64,
    ids: [String; 3],
) -> [Element; 2] {
    let p = qr_panel_x(cut);
    let [qr_id, text_id, group] = ids;
    let (text_w, text_h) = QR_TEXT_BOX;
    [
        Element {
            id: qr_id,
            column: column.to_owned(),
            x: p + QR_SYMBOL_OFFSET,
            y: QR_SYMBOL_OFFSET,
            width: QR_SYMBOL_SIZE,
            height: QR_SYMBOL_SIZE,
            rotation: 0.0,
            color: Color::K100,
            panel: Some(Panel {
                offset_x: -QR_SYMBOL_OFFSET,
                offset_y: -QR_SYMBOL_OFFSET,
                width: QR_PANEL_WIDTH,
                height: BAND_HEIGHT,
            }),
            kind: Kind::Qr,
            group: Some(group.clone()),
        },
        Element {
            id: text_id,
            column: column.to_owned(),
            x: p + QR_TEXT_CENTER_X - text_w / 2.0,
            y: QR_TEXT_BASELINE - cap5_mm / 2.0 - text_h / 2.0,
            width: text_w,
            height: text_h,
            rotation: 0.0,
            color: Color::K100,
            panel: None,
            kind: Kind::Text {
                font: Font::GeistMonoBold,
                size_pt: QR_TEXT_SIZE_PT,
                align: Align::Center,
            },
            group: Some(group),
        },
    ]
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
