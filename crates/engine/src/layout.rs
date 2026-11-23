//! Panel contents, measured from the reference samples (see the spec's
//! "Add-on placement"). Millimetres are wristband- or panel-local, with
//! y = 0 at the top; sizes are in points.

/// The wristband (and each slot) is 225 × 20 mm.
pub const WRISTBAND_WIDTH: f64 = 225.0;
pub const WRISTBAND_HEIGHT: f64 = 20.0;

/// QR panel: 18 mm wide, full height.
pub const QR_PANEL_WIDTH: f64 = 18.0;
/// The QR symbol fills the 16 × 16 mm square at (1, 1) of the panel.
pub const QR_SYMBOL_OFFSET: f64 = 1.0;
pub const QR_SYMBOL_SIZE: f64 = 16.0;
/// QR text: Geist Mono Bold 5 pt, centered by advance width on x, baseline y.
pub const QR_TEXT_SIZE_PT: f64 = 5.0;
pub const QR_TEXT_CENTER_X: f64 = 9.0279;
pub const QR_TEXT_BASELINE: f64 = 18.9943;
pub const QR_TEXT_MAX: usize = 15;

/// Sequential-number panel: 5 mm wide, full height.
pub const NUMBER_PANEL_WIDTH: f64 = 5.0;
/// Number text: Geist Mono Bold 7 pt, rotated 90° CCW, centered by advance
/// width along the panel and by cap height across it.
pub const NUMBER_TEXT_SIZE_PT: f64 = 7.0;
pub const NUMBER_TEXT_CENTER_ALONG: f64 = 9.9650;
pub const NUMBER_TEXT_CENTER_ACROSS: f64 = 2.5;
pub const NUMBER_TEXT_MAX: usize = 11;
