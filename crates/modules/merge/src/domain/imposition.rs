//! Where each record goes on a sheet (the earlier spec's "Orientation &
//! order"): 2 columns × 15 rows of 225 × 20 mm slots. The closure end faces
//! the sheet centre, so with a left cut the left column is turned 180°
//! (and with a right cut the right one); a turned column is filled bottom
//! to top, following the wristband's own reading direction.

use super::SecurityCut;

/// Defined once in `kemxtri-production`, which the server's stock rules share.
pub(crate) const SLOTS_PER_SHEET: u32 = kemxtri_production::SLOTS_PER_SHEET;
const ROWS: u32 = 15;
const COLUMN_X: [f64; 2] = [2.5, 227.5];
/// The grid sits 0.065 mm below centre on the 315 mm sheet, as the
/// template's marks do.
const FIRST_ROW_Y: f64 = 7.565;
const ROW_PITCH: f64 = 20.0;

/// A slot's top-left on the sheet (mm, y down) and whether the wristband
/// in it is turned 180°.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Slot {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) rotate_180: bool,
}

/// The slot of the record at `position` (0 to 29) on its sheet: 0–14 in
/// the left column, 15–29 in the right one.
pub(crate) fn slot(position: u32, cut: SecurityCut) -> Slot {
    let position = position % SLOTS_PER_SHEET;
    let column = (position / ROWS) as usize;
    let index = position % ROWS;
    let rotated = match cut {
        SecurityCut::Left => column == 0,
        SecurityCut::Right => column == 1,
    };
    let row = if rotated { ROWS - 1 - index } else { index };
    Slot {
        x: COLUMN_X[column],
        y: FIRST_ROW_Y + ROW_PITCH * f64::from(row),
        rotate_180: rotated,
    }
}

/// Sheets needed for `rows` records.
pub(crate) fn sheet_count(rows: u32) -> u32 {
    rows.div_ceil(SLOTS_PER_SHEET)
}
