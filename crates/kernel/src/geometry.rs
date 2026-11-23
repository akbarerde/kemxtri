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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::Mm;

    #[test]
    fn rect_edges() {
        let slot = Rect::new(2.5, 7.565, 225.0, 20.0);
        assert!(slot.right().approx_eq(Mm(227.5), Mm(1e-9)));
        assert!(slot.bottom().approx_eq(Mm(27.565), Mm(1e-9)));
    }

    #[test]
    fn contains_rect_with_tolerance() {
        let sheet = Rect::new(0.0, 0.0, 455.0, 315.0);
        assert!(sheet.contains_rect(&Rect::new(227.5, 287.565, 225.0, 20.0), Mm(0.0)));
        assert!(!sheet.contains_rect(&Rect::new(231.0, 0.0, 225.0, 20.0), Mm(0.001)));
    }
}
