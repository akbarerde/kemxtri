//! The dataset module: a wristband's data as columns and rows, imported
//! from a file or created (UID, sequential number, static text), the
//! registry of issued UIDs, and the lock after export.

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{
    AppendCheckDto, CodeSearch, CodeSourceDto, CodeStatusDto, CodeTotalsDto, ColumnDto,
    ColumnInput, ColumnKindDto, DataDto, DataSourceDto, EditColumnsInput, IssuedCodeDto, RowDto,
    RowsPageDto, TablePreviewDto,
};
pub use application::error::{DatasetsError, Locked};
pub use application::facade::Datasets;
pub use application::registry::{CodeRegistry, LocalOnly, RegistryError};
pub use application::table::{read_table, table_data};

use kemxtri_kernel::portable::PortableTable;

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

/// Tables holding one project's rows, in insert order (for project files).
/// The code registry travels too, so an imported project's codes are never
/// issued again here. It is merged, never replaced: codes issued here
/// after the file was made stay registered (retired).
pub fn portable_tables() -> &'static [PortableTable] {
    const TABLES: &[PortableTable] = &[
        PortableTable::by_wristband("dataset_sources"),
        PortableTable::by_wristband("dataset_columns"),
        PortableTable::by_wristband("dataset_rows"),
        PortableTable::merged_by_wristband("dataset_issued_codes"),
        PortableTable::by_wristband("dataset_code_clashes"),
        PortableTable::by_wristband("dataset_locks"),
        PortableTable::by_wristband("dataset_lock_events"),
    ];
    TABLES
}
