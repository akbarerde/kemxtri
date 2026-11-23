//! Standard add-on placement (the spec's "Add-on placement" table).
//!
//! Positions are the panels' left edges in mm from the left of an upright
//! 225 × 20 mm wristband. Both panels span the full 20 mm height.

/// Which end of the artwork carries the security-cut closure tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityCut {
    Left,
    Right,
}

/// Which add-ons a wristband prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddOns {
    pub qr_code: bool,
    pub sequential_number: bool,
}

/// Left edges (mm) of the QR panel (18 mm wide) and the sequential-number
/// panel (5 mm wide); `None` when that add-on is off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub qr_panel_x_mm: Option<f64>,
    pub number_panel_x_mm: Option<f64>,
}

/// The standard placement, measured from the reference samples. The panels
/// sit just inside the 25 mm security-cut zone; with both add-ons the
/// number moves to the far end.
pub fn standard_placement(cut: SecurityCut, add_ons: AddOns) -> Placement {
    let (qr, number_with_qr, number_alone) = match cut {
        SecurityCut::Left => (25.0, 220.0, 25.0),
        SecurityCut::Right => (182.0, 0.0, 195.0),
    };
    Placement {
        qr_panel_x_mm: add_ons.qr_code.then_some(qr),
        number_panel_x_mm: add_ons.sequential_number.then_some(if add_ons.qr_code {
            number_with_qr
        } else {
            number_alone
        }),
    }
}
