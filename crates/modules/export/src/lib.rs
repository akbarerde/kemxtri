//! Export module: every generation run of a wristband (which rows, which
//! sheet numbers, when). "New rows only" continues from the printed output,
//! reprints find a sheet's rows in it, and the dashboard counts sheets from
//! the runs. Runs are history: they stay when
//! a wristband is deleted.
//!
//! `domain` is pure; [`Exports`] (the application facade), its DTOs and
//! errors are the public surface. The composition root registers
//! [`migrations`] under [`MODULE`].

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{DayTotals, PrintedSheet, RunDto, RunInput, ScopeDto};
pub use application::{error::ExportsError, facade::Exports};

use kemxtri_kernel::portable::PortableTable;

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "export";

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}

/// Tables holding one project's rows, in insert order (for project files).
pub fn portable_tables() -> &'static [PortableTable] {
    const TABLES: &[PortableTable] = &[PortableTable::by_wristband("export_runs")];
    TABLES
}
