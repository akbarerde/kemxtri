//! Production rules the server and Studio must compute the same way.

mod numbering;

pub use numbering::DecimalNumberFormat;
pub mod qc;
pub mod shipping;

/// Wristbands on one printed sheet.
pub const SLOTS_PER_SHEET: u32 = 30;

/// The sheets still to print for `quantity` wristbands. `printed_last_row`
/// is the last row of the printed output while the wristband stays locked
/// after a Generate (`None` otherwise): new rows always start a new sheet,
/// and without a printed output the next run prints every row.
pub fn sheets_to_reserve(quantity: u32, printed_last_row: Option<u32>) -> u32 {
    quantity
        .saturating_sub(printed_last_row.unwrap_or(0))
        .div_ceil(SLOTS_PER_SHEET)
}
