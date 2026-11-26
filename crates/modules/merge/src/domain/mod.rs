//! Pure layout rules: elements, their limits, and the standard presets.

mod element;
mod error;
mod imposition;
mod presets;

pub(crate) use element::{Align, Color, Element, Font, Kind, Panel, QrCaption, validate};
pub(crate) use error::DomainError;
pub(crate) use imposition::{SLOTS_PER_SHEET, Slot, sheet_count, slot};
pub(crate) use presets::{SecurityCut, combine_legacy_qr, number_panel, qr_panel};

/// A QR module smaller than this (mm) is a preflight problem.
pub(crate) const MIN_QR_MODULE_MM: f64 = 0.5;
