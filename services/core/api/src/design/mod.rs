//! F03-02: Organizer's design editor and Studio's review share one revision.
//!
//! `store` holds the use cases on the caller's transaction, `routes` the HTTP
//! surface. The design model, renderer and approval rules live in
//! `kemxtri-merge`; the tables are append-only, so a stored revision, its proof
//! and its decisions stay as they were whatever the catalog does later.

mod routes;
pub mod store;

use kemxtri_postgres::ModuleMigrations;

pub use routes::router;

pub const MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "design_revisions",
    schema: "wristbands",
    steps: &[(1, include_str!("design.sql"))],
};
