//! Points, sizes and axis-aligned rectangles in millimetres.
//! The origin is the top-left corner; y grows downwards.

use crate::units::Mm;

/// A position.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Point {
    pub x: Mm,
    pub y: Mm,
}

/// A width and height.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Size {
    pub width: Mm,
    pub height: Mm,
}

/// An axis-aligned rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    /// Builds a rectangle from millimetre values.
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            origin: Point { x: Mm(x), y: Mm(y) },
            size: Size {
                width: Mm(width),
                height: Mm(height),
            },
        }
    }

    /// The x coordinate of the right edge.
    pub fn right(&self) -> Mm {
        self.origin.x + self.size.width
    }

    /// The y coordinate of the bottom edge.
    pub fn bottom(&self) -> Mm {
        self.origin.y + self.size.height
    }

    /// True when `other` lies inside `self`, allowing each edge to overshoot
    /// by at most `tol`.
    pub fn contains_rect(&self, other: &Rect, tol: Mm) -> bool {
        other.origin.x.0 >= self.origin.x.0 - tol.0
            && other.origin.y.0 >= self.origin.y.0 - tol.0
            && other.right().0 <= self.right().0 + tol.0
            && other.bottom().0 <= self.bottom().0 + tol.0
    }
}
