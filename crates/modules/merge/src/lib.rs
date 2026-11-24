//! Merge module: a wristband's canvas layout, the text and QR elements
//! printed on its artwork, each bound to a data column, and the standard
//! presets measured from the reference samples.
//!
//! `domain` is pure; [`Layouts`] (the application facade), its DTOs and
//! errors are the public surface, plus [`engine_element`], the adapter that
//! hands an element and its value to the print engine. The composition root
//! registers [`migrations`] under [`MODULE`].

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{
    AlignDto, ColorDto, CutDto, ElementDto, ElementKindDto, FontDto, LayoutDto, PanelDto,
};
pub use application::{error::LayoutsError, facade::Layouts};
pub use infrastructure::engine::engine_element;

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "merge";

/// A QR module smaller than this (mm) is a preflight problem.
pub const MIN_QR_MODULE_MM: f64 = domain::MIN_QR_MODULE_MM;

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
