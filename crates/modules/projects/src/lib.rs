//! Projects module: projects and the wristbands ordered for them.
//!
//! `domain` is pure; [`Projects`] (the application facade), its DTOs and
//! errors are the only public surface. The composition root registers
//! [`migrations`] under [`MODULE`].

mod application;
mod domain;
mod infrastructure;

pub use application::{dto::*, error::ProjectsError, facade::Projects};

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "projects";

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
