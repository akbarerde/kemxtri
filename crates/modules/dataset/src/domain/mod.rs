//! Pure dataset rules: no IO, no serialization, no randomness of its own.

mod alphabet;
mod defaults;
mod error;
mod generator;
mod import_rules;
mod number_format;
mod qr_format;

pub(crate) use alphabet::is_code_text;
pub(crate) use defaults::{default_number_format, default_qr_format};
pub(crate) use error::DomainError;
pub(crate) use generator::{RandomSource, generate};
pub(crate) use import_rules::{CodeCheck, check_codes};
pub(crate) use number_format::NumberFormat;
pub(crate) use qr_format::{QrCharset, QrFormat};

/// The most characters a QR text may have (16 mm ÷ 1.059 mm pitch).
pub(crate) const QR_TEXT_MAX: usize = 15;
/// The most characters a number text may have (20 mm panel, reference
/// end margins kept).
pub(crate) const NUMBER_TEXT_MAX: usize = 11;
