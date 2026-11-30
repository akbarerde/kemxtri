//! Local purchasing documents. The composition root supplies master-data
//! snapshots and applies the requested stock movements in the same transaction.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    dto::*,
    error::PurchasingError,
    facade::Purchasing,
    reports::{
        BillPosting, BillReportHeader, BillReportLine, BillReportRow, OrderPosting,
        PaymentMadePosting, ReceiptPosting,
    },
};

/// Module name.
pub const MODULE: &str = "purchasing";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "purchasing";

pub fn migrations() -> kemxtri_postgres::ModuleMigrations {
    kemxtri_postgres::ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: infrastructure::migrations::MIGRATIONS,
    }
}
