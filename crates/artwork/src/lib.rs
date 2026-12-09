//! Artwork module: the artwork PDF of each wristband.
//!
//! `domain` is pure; [`Artworks`] (the application facade), its DTO and
//! errors are the only public surface. Files live in a content-addressed
//! asset folder; the composition root registers [`migrations`] under
//! [`MODULE`].

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{ArtworkDto, ArtworkFileDto, ArtworkFitDto, ArtworkKindDto};
pub use application::{error::ArtworksError, facade::Artworks};

use kemxtri_kernel::portable::PortableTable;

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "artwork";

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}

/// Tables holding one project's rows, in insert order (for project files).
pub fn portable_tables() -> &'static [PortableTable] {
    const TABLES: &[PortableTable] = &[PortableTable::by_wristband("artwork_artworks")];
    TABLES
}
