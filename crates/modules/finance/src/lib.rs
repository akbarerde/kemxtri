//! The double-entry ledger. Only its own tables are read or written here.

mod application;
mod domain;
mod infrastructure;

pub use application::{Finance, accounts::AccountTotal, dto::*, error::FinanceError};
pub use domain::PostingLine;

pub const MODULE: &str = "finance";

pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
