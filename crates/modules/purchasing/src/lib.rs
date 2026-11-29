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

pub const MODULE: &str = "purchasing";

pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
