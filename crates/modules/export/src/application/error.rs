//! Use-case errors.

use kemxtri_kernel::message::Message;

/// Why an export use case failed; [`ExportsError::message`] is what the UI
/// shows.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ExportsError {
    /// The run's ranges are empty or start before 1.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl ExportsError {
    /// What the UI shows, in its language.
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}
