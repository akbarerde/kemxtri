//! The organizer data: business profiles, and the price tables Console edits
//! for the organizer dashboard (one draft and the published versions). The
//! old Console-to-server sync, its settings and its outbox are retired and
//! are not part of this crate.

mod application;
pub mod application_form;
pub mod catalog;
mod domain;
mod infrastructure;
pub mod late_confirmation;
pub mod onboarding;
pub mod shipping;
pub mod tenant;
pub mod verification_queue;

pub use application::{error::OrganizerError, facade::Organizer};
pub use domain::retention;
pub use domain::verification;
pub use domain::{Profile, ProfileInput};
use kemxtri_postgres::ModuleMigrations;

/// Module name. (The SQLite tables of the old Console module were named
/// `portal_*`; the PostgreSQL schema is `organizer`.)
pub const MODULE: &str = "organizer";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "organizer";

pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: infrastructure::migrations::MIGRATIONS,
    }
}
