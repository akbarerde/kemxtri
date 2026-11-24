//! Projects module: projects and the wristbands ordered for them.
//!
//! `domain` is pure; [`Projects`] (the application facade), its DTOs and
//! errors are the only public surface. The composition root registers
//! [`migrations`] under [`MODULE`].

mod application;
mod domain;
mod infrastructure;

pub use application::{dto::*, error::ProjectsError, facade::Projects};

use kemxtri_kernel::portable::{OnImport, Owner, PortableTable};

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "projects";

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}

/// Tables holding one project's rows, in insert order (for project files).
pub fn portable_tables() -> &'static [PortableTable] {
    const TABLES: &[PortableTable] = &[
        PortableTable {
            table: "projects_projects",
            key: "id",
            owner: Owner::Project,
            on_import: OnImport::Replace,
        },
        PortableTable {
            table: "projects_wristbands",
            key: "project_id",
            owner: Owner::Project,
            on_import: OnImport::Replace,
        },
    ];
    TABLES
}
