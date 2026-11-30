//! Sales documents for this PC.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    dto::*,
    error::SalesError,
    facade::{InvoiceAmounts, InvoiceReportRow, PaymentPosting, Sales},
};
pub use domain::local_date;

/// Module name.
pub const MODULE: &str = "sales";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "sales";

pub fn migrations() -> kemxtri_postgres::ModuleMigrations {
    kemxtri_postgres::ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: infrastructure::migrations::MIGRATIONS,
    }
}
