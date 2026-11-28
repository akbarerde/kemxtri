//! A canvas element and the layout limits.
//!
//! Millimetres, origin at the wristband's top-left, y down. `x`, `y` is
//! the unrotated box's top-left; `rotation` is counter-clockwise degrees
//! about the box centre.

use std::collections::HashSet;

use super::DomainError;

/// The most elements a layout holds.
pub(crate) const MAX_ELEMENTS: usize = 20;
pub(crate) const PANEL_INSET_MM: f64 = 1.0;
pub(crate) const MAX_TEXT_SIZE_PT: f64 = 72.0;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextFit {
    Content,
    Panel,
    FillPanel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Text {
        font: Font,
        size_pt: f64,
        align: Align,
        fit: Option<TextFit>,
    },
    /// A square: `width` = `height` = the size.
    Qr { caption: Option<QrCaption> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct QrCaption {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
    pub(crate) size_pt: f64,
    pub(crate) font: Font,
    pub(crate) align: Align,
}

/// CMYK percentages, 0 to 100.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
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

    fn is_valid(self) -> bool {
        [self.c, self.m, self.y, self.k]
            .into_iter()
            .all(|v| within(v, 0.0, 100.0))
    }
}

/// A background behind the element, relative to the box's top-left
/// in the element's own frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Panel {
    pub(crate) hidden: bool,
    pub(crate) color: Color,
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
            Kind::Qr { caption } => {
                if !within(e.width, 8.0, 20.0) || e.height != e.width {
                    return Err(DomainError::QrSize { n });
                }
                if let Some(c) = caption {
                    if !within(c.x, -4.0, 4.0)
                        || !within(c.y, -4.0, 4.0)
                        || !within(c.width, 0.01, 4.0)
                        || !within(c.height, 0.01, 4.0)
                    {
                        return Err(DomainError::Box { n });
                    }
                    if !within(c.size_pt, 0.05, 9.0) {
                        return Err(DomainError::TextSize { n });
                    }
                }
            }
            Kind::Text { size_pt, .. } => {
                if !within(e.width, 1.0, 225.0) || !within(e.height, 1.0, 40.0) {
                    return Err(DomainError::Box { n });
                }
                if !within(size_pt, 3.0, MAX_TEXT_SIZE_PT) {
                    return Err(DomainError::TextSize { n });
                }
            }
        }
        if !(0.0..360.0).contains(&e.rotation) {
            return Err(DomainError::Rotation { n });
        }
        if !e.color.is_valid() || e.panel.is_some_and(|p| !p.color.is_valid()) {
            return Err(DomainError::Color { n });
        }
        if !within(e.x, -225.0, 450.0) || !within(e.y, -20.0, 40.0) {
            return Err(DomainError::Position { n });
        }
        if let Some(p) = e.panel {
            // Allow 1 mm of padding on both sides of the largest text box.
            let fits = within(p.width, 0.1, 227.0)
                && within(p.height, 0.1, 42.0)
                && within(p.offset_x, -225.0, 225.0)
                && within(p.offset_y, -225.0, 225.0);
            if !fits {
                return Err(DomainError::Panel { n });
            }
        }
    }
    Ok(())
}
