//! Use-case errors.

/// Why an export use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ExportsError {
    /// The run's ranges are empty or start before 1.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}
