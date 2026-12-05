//! Inventory module: the items kept in the warehouse, each with a code, a
//! name and a category, a history of costed stock movements, the sheets
//! wristbands reserve, and Stock Opname documents. Items of the
//! [`MATERIAL_CATEGORY`] are the materials a wristband can be made of.
//!
//! `domain` is pure; [`Inventory`] (the application facade), its DTOs and
//! errors are the public surface. The composition root registers
//! [`migrations`] under [`MODULE`]. Items belong to this PC, not to a
//! project, so the module has no portable tables.

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{
    CategoryDto, ItemDto, ItemInput, MaterialStockDto, MovementKindDto, OpnameDto, OpnameInput,
    OpnameLineDto, OpnameLineInput, OpnameStatus, OpnameSummaryDto, StockDirection,
    StockMovementDto, StockMovementInput,
};
pub use application::{
    error::InventoryError,
    facade::{Inventory, MovementPosted, SheetsTaken},
    opname::OpnamePosted,
};
pub use domain::{MATERIAL_CATEGORY, STOCK_REFERENCE_MAX};

/// Module name.
pub const MODULE: &str = "inventory";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "inventory";

/// This module's ordered schema steps.
pub fn migrations() -> kemxtri_postgres::ModuleMigrations {
    kemxtri_postgres::ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: infrastructure::migrations::MIGRATIONS,
    }
}
