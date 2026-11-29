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

pub const MODULE: &str = "sales";

pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
