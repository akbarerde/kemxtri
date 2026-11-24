//! Pure artwork rules: no IO, no serialization, no engine.

mod artwork;
mod error;

pub(crate) use artwork::{ArtworkFacts, ArtworkKind, ArtworkRules, FileName, Placement};
pub(crate) use error::DomainError;
