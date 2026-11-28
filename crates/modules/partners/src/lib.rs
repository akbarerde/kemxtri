//! Customer and supplier master data for this PC.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    dto::{PartnerDto, PartnerInput, PartnerKind},
    error::PartnersError,
    facade::Partners,
};

/// Module name and table prefix.
pub const MODULE: &str = "partners";

pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
