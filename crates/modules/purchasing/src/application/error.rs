use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError, MessageDto};

use crate::infrastructure::postgres::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum PurchasingError {
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    #[error("{message}")]
    Conflict {
        field: &'static str,
        message: Message,
    },
    #[error("Purchasing document not found")]
    NotFound,
    /// Someone else saved the document since it was loaded.
    #[error("Someone else changed this document.")]
    VersionConflict,
    #[error("Storage error: {0}")]
    Storage(String),
}

impl From<postgres::Error> for PurchasingError {
    fn from(error: postgres::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<StoreError> for PurchasingError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Postgres(error) => error.into(),
            StoreError::Corrupt(what) => Self::Storage(format!("Stored {what} breaks its rules.")),
        }
    }
}

impl From<PurchasingError> for CommandError {
    fn from(error: PurchasingError) -> Self {
        let (message, text) = (error.to_string(), MessageDto::from(error.message()));
        match error {
            PurchasingError::Invalid { field, .. } => CommandError::Validation {
                field: field.to_owned(),
                message,
                text,
            },
            PurchasingError::Conflict { field, .. } => CommandError::Conflict {
                field: field.to_owned(),
                message,
                text,
            },
            PurchasingError::VersionConflict => CommandError::Conflict {
                field: "version".to_owned(),
                message,
                text,
            },
            PurchasingError::NotFound => CommandError::NotFound { message, text },
            PurchasingError::Storage(_) => CommandError::Database { message, text },
        }
    }
}

impl PurchasingError {
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } | Self::Conflict { message, .. } => message.clone(),
            Self::NotFound => Message::new("error.purchasing.notFound"),
            Self::VersionConflict => Message::new("error.conflict"),
            Self::Storage(error) => Message::new("error.storage").with("detail", error.as_str()),
        }
    }

    pub(crate) fn invalid(field: &'static str, key: &'static str) -> Self {
        Self::Invalid {
            field,
            message: Message::new(key),
        }
    }

    pub(crate) fn conflict(field: &'static str, key: &'static str) -> Self {
        Self::Conflict {
            field,
            message: Message::new(key),
        }
    }
}
