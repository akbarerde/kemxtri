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
    QrCaptionDto, TextFitDto,
};
pub use application::{error::LayoutsError, facade::Layouts};
pub use infrastructure::engine::engine_element;

/// Wristbands per sheet.
pub const SLOTS_PER_SHEET: u32 = domain::SLOTS_PER_SHEET;

/// A slot's top-left on the sheet (mm, y down) and whether its wristband is
/// turned 180°.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotDto {
    pub x_mm: f64,
    pub y_mm: f64,
    pub rotate_180: bool,
}

/// The slot of the record at `position` (0 to 29) on its sheet, for the
/// wristband's security cut.
pub fn slot(position: u32, cut: CutDto) -> SlotDto {
    let s: domain::Slot = domain::slot(position, cut.into());
    SlotDto {
        x_mm: s.x,
        y_mm: s.y,
        rotate_180: s.rotate_180,
    }
}

/// Sheets needed for `rows` records.
pub fn sheet_count(rows: u32) -> u32 {
    domain::sheet_count(rows)
}

use kemxtri_kernel::portable::PortableTable;

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "merge";

/// A QR module smaller than this (mm) is a preflight problem.
pub const MIN_QR_MODULE_MM: f64 = domain::MIN_QR_MODULE_MM;

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}

/// Tables holding one project's rows, in insert order (for project files).
pub fn portable_tables() -> &'static [PortableTable] {
    const TABLES: &[PortableTable] = &[PortableTable::by_wristband("merge_layouts")];
    TABLES
}
