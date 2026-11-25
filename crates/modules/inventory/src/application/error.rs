//! Use-case errors.

use crate::domain::DomainError;

/// Why an inventory use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum InventoryError {
    /// An input field breaks a rule; `field` is `name` or `category`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// No such item; also used for ids that are not UUIDs.
    #[error("Item not found")]
    NotFound { id: String },
    /// The category already has an item with this name, ignoring case.
    #[error("“{name}” is already in {category}.")]
    Duplicate { name: String, category: String },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl From<DomainError> for InventoryError {
    fn from(error: DomainError) -> Self {
        let (field, message) = match error {
            DomainError::Empty { field } => (field, format!("{} is required", label(field))),
            DomainError::TooLong { field, max } => (
                field,
                format!("{} must be at most {max} characters", label(field)),
            ),
        };
        Self::Invalid { field, message }
    }
}

impl From<rusqlite::Error> for InventoryError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

fn label(field: &str) -> &str {
    match field {
        "name" => "Name",
        "category" => "Category",
        other => other,
    }
}
