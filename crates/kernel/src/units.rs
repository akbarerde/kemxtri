//! Physical lengths. Everything in Kemxtri is specified in millimetres;
//! points (1/72 inch) appear only at the PDF boundary.

use std::ops::{Add, Mul, Neg, Sub};

/// PDF points per millimetre.
pub const PT_PER_MM: f64 = 72.0 / 25.4;

/// A length in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct Mm(pub f64);

/// A length in PDF points (1/72 inch).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)]
pub struct Pt(pub f64);

impl Mm {
    /// Converts to points.
    pub fn to_pt(self) -> Pt {
        Pt(self.0 * PT_PER_MM)
    }

    /// True when `self` and `other` differ by at most `tol`.
    pub fn approx_eq(self, other: Mm, tol: Mm) -> bool {
        (self.0 - other.0).abs() <= tol.0
    }
}

impl Pt {
    /// Converts to millimetres.
    pub fn to_mm(self) -> Mm {
        Mm(self.0 / PT_PER_MM)
    }
}

impl Add for Mm {
    type Output = Mm;
    fn add(self, rhs: Mm) -> Mm {
        Mm(self.0 + rhs.0)
    }
}

impl Sub for Mm {
    type Output = Mm;
    fn sub(self, rhs: Mm) -> Mm {
        Mm(self.0 - rhs.0)
    }
}

impl Neg for Mm {
    type Output = Mm;
    fn neg(self) -> Mm {
        Mm(-self.0)
    }
}

impl Mul<f64> for Mm {
    type Output = Mm;
    fn mul(self, rhs: f64) -> Mm {
        Mm(self.0 * rhs)
    }
}
