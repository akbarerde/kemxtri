//! Customer and supplier master data.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    dto::{PartnerDto, PartnerInput, PartnerKind},
    error::PartnersError,
    facade::Partners,
};
use kemxtri_postgres::ModuleMigrations;

/// Module name.
pub const MODULE: &str = "partners";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "partners";

pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: infrastructure::migrations::MIGRATIONS,
    }
}
