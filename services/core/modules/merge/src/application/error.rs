//! Use-case errors.

use kemxtri_kernel::message::Message;

use crate::domain::DomainError;

/// Why a layout use case failed; [`LayoutsError::message`] is what the UI
/// shows.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum LayoutsError {
    /// The layout breaks a rule; `field` is `"elements"`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl LayoutsError {
    /// What the UI shows, in its language.
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<DomainError> for LayoutsError {
    fn from(error: DomainError) -> Self {
        Self::Invalid {
            field: "elements",
            message: error.message(),
        }
    }
}
