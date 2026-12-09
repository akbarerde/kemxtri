//! Pure domain model: no IO, no serialization.

pub(crate) mod column;
mod defaults;
mod error;
mod generator;

pub(crate) use column::{Column, ColumnKind, column_name};
pub(crate) use defaults::default_prefix;
pub(crate) use error::DomainError;
pub(crate) use generator::{RandomSource, generate};
