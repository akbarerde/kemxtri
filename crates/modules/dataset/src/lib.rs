//! Dataset module: the data printed on each wristband.
//!
//! QR codes (generated, imported or typed in), sequential numbers, a
//! registry that never issues the same generated code twice, and the lock
//! that freezes a wristband after export. `domain` is pure; [`Datasets`]
//! (the application facade), its DTOs and errors are the only public
//! surface. The composition root registers [`migrations`] under
//! [`MODULE`].

mod application;
mod domain;
mod infrastructure;

pub use application::dto::{
    AddOnsInput, CodeCheckDto, DatasetDto, NumberFormatDto, QrCharsetDto, QrFormatDto, QrSourceDto,
    RecordRowDto, RecordsPageDto, RowProblemDto,
};
pub use application::error::DatasetsError;
pub use application::facade::Datasets;
pub use application::table::{ColumnDto, TableDto, column_rows, read_table};

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "dataset";

/// This module's ordered `(version, sql)` schema steps.
pub fn migrations() -> &'static [(u32, &'static str)] {
    infrastructure::migrations::MIGRATIONS
}
