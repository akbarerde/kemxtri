//! Use-case errors.

use crate::domain::DomainError;

/// Why a layout use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LayoutsError {
    /// The layout breaks a rule; `field` is `"elements"`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl From<DomainError> for LayoutsError {
    fn from(error: DomainError) -> Self {
        Self::Invalid {
            field: "elements",
            message: error.to_string(),
        }
    }
}
