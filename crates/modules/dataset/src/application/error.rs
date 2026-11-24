//! Use-case errors.

use crate::domain::DomainError;

/// Why a dataset use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DatasetsError {
    /// An input breaks a rule. `field` is `columns`, `quantity` or `file`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// The wristband was exported and is locked; `what` names what can't
    /// change (for example "data").
    #[error("This wristband was exported, so its {what} can't change. Unlock it first.")]
    Locked { what: &'static str },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl DatasetsError {
    pub(crate) fn invalid(field: &'static str, message: impl Into<String>) -> Self {
        Self::Invalid {
            field,
            message: message.into(),
        }
    }

    pub(crate) fn domain(field: &'static str) -> impl Fn(DomainError) -> Self {
        move |error| Self::invalid(field, error.to_string())
    }
}

impl From<String> for DatasetsError {
    fn from(message: String) -> Self {
        Self::Storage(message)
    }
}
