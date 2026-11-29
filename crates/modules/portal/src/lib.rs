//! Local state for the Console's connection to the organizer portal.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    dto::{OutboxItem, PortalSettingsDto, PortalSettingsInput},
    error::PortalError,
    facade::Portal,
};

pub const MODULE: &str = "portal";

pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
