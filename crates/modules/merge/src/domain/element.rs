//! A canvas element and the layout limits.
//!
//! Millimetres, origin at the wristband's top-left, y down. `x`, `y` is
//! the unrotated box's top-left; `rotation` is counter-clockwise degrees
//! about the box centre.

use std::collections::HashSet;

use super::DomainError;

/// The most elements a layout holds.
pub(crate) const MAX_ELEMENTS: usize = 20;
const MAX_ID_LEN: usize = 64;
const MAX_COLUMN_LEN: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Font {
    GeistMonoBold,
    GeistBold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Text {
        font: Font,
        size_pt: f64,
        align: Align,
    },
    /// A square: `width` = `height` = the size.
    Qr,
}

/// CMYK percentages, 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Color {
    pub(crate) c: f64,
    pub(crate) m: f64,
    pub(crate) y: f64,
    pub(crate) k: f64,
}

impl Color {
    pub(crate) const K100: Color = Color {
        c: 0.0,
        m: 0.0,
        y: 0.0,
        k: 100.0,
    };
}

/// A white knock-out behind the element, relative to the box's top-left
/// in the element's own frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Panel {
    pub(crate) offset_x: f64,
    pub(crate) offset_y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Element {
    pub(crate) id: String,
    /// The data column, matched by name ignoring case.
    pub(crate) column: String,
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) rotation: f64,
    pub(crate) color: Color,
    pub(crate) panel: Option<Panel>,
    pub(crate) kind: Kind,
    /// Elements sharing this id move as one in the editor (one level).
    pub(crate) group: Option<String>,
}

fn within(v: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&v)
}

/// Checks every element against the layout limits.
pub(crate) fn validate(elements: &[Element]) -> Result<(), DomainError> {
    if elements.len() > MAX_ELEMENTS {
        return Err(DomainError::TooMany);
    }
    let mut ids = HashSet::new();
    for (i, e) in elements.iter().enumerate() {
        let n = i + 1;
        if e.id.is_empty() || e.id.len() > MAX_ID_LEN || !ids.insert(e.id.as_str()) {
            return Err(DomainError::Id { n });
        }
        if let Some(group) = &e.group
            && (group.is_empty() || group.len() > MAX_ID_LEN)
        {
            return Err(DomainError::Group { n });
        }
        let column = e.column.trim();
        if column.is_empty() || column.chars().count() > MAX_COLUMN_LEN {
            return Err(DomainError::Column { n });
        }
        match e.kind {
            Kind::Qr => {
                if !within(e.width, 8.0, 20.0) || e.height != e.width {
                    return Err(DomainError::QrSize { n });
                }
            }
            Kind::Text { size_pt, .. } => {
                if !within(e.width, 1.0, 225.0) || !within(e.height, 1.0, 40.0) {
                    return Err(DomainError::Box { n });
                }
                if !within(size_pt, 3.0, 72.0) {
                    return Err(DomainError::TextSize { n });
                }
            }
        }
        if !(0.0..360.0).contains(&e.rotation) {
            return Err(DomainError::Rotation { n });
        }
        let c = e.color;
        if ![c.c, c.m, c.y, c.k].iter().all(|&v| within(v, 0.0, 100.0)) {
            return Err(DomainError::Color { n });
        }
        if !within(e.x, -225.0, 450.0) || !within(e.y, -20.0, 40.0) {
            return Err(DomainError::Position { n });
        }
        if let Some(p) = e.panel {
            let fits = within(p.width, 0.1, 225.0)
                && within(p.height, 0.1, 40.0)
                && within(p.offset_x, -225.0, 225.0)
                && within(p.offset_y, -225.0, 225.0);
            if !fits {
                return Err(DomainError::Panel { n });
            }
        }
    }
    Ok(())
}
