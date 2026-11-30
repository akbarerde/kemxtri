//! The double-entry ledger. Only its own tables are read or written here.

mod application;
mod domain;
mod infrastructure;

pub use application::{Finance, accounts::AccountTotal, dto::*, error::FinanceError};
pub use domain::PostingLine;

/// Module name.
pub const MODULE: &str = "finance";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "finance";

pub fn migrations() -> kemxtri_postgres::ModuleMigrations {
    kemxtri_postgres::ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: infrastructure::migrations::MIGRATIONS,
    }
}
