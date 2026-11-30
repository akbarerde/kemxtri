//! Read models and use cases that span modules. Modules never depend on
//! each other; they meet only here, through their public APIs.

pub mod backup;
pub mod canvas;
pub mod cascade;
pub mod dashboard;
pub mod dataset;
pub mod finance;
pub mod generate;
pub mod history;
pub mod ledger;
pub(crate) mod organizer;
pub mod partners;
pub mod preview;
pub mod project_file;
pub mod purchasing;
pub mod reports;
pub mod sales;
pub mod status;
pub mod stock;
pub mod wristband;
