//! Local state for the Console's connection to the organizer dashboard.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    dto::{OrganizerSettingsDto, OrganizerSettingsInput, OutboxItem},
    error::OrganizerError,
    facade::Organizer,
};

pub const MODULE: &str = "portal";

pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
