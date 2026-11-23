//! Pure artwork rules: no IO, no serialization, no engine.

mod artwork;
mod error;

pub(crate) use artwork::{ArtworkFacts, ArtworkRules, FileName};
pub(crate) use error::DomainError;
