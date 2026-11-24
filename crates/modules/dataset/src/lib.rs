//! The dataset module: a wristband's data as columns and rows, imported
//! from a file or created (UID, sequential number, static text), the
//! registry of issued UIDs, and the lock after export.

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{
    AppendCheckDto, ColumnDto, ColumnInput, ColumnKindDto, DataDto, DataSourceDto, RowDto,
    RowsPageDto, TablePreviewDto,
};
pub use application::error::DatasetsError;
pub use application::facade::Datasets;
pub use application::table::{read_table, table_data};

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "dataset";

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}

/// The default UID and sequential-number prefix for a category: its
/// letters and digits, upper case, first 4 (`Day Pass` → `DAYP`).
pub fn default_prefix(category: &str) -> String {
    domain::default_prefix(category)
}
