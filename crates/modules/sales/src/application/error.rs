//! Sales failures and bilingual message keys.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError, MessageDto};

use super::dto::SalesStatus;
use crate::infrastructure::postgres::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum SalesError {
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    #[error("Sales document not found")]
    NotFound,
    #[error("{number} has status {status:?}")]
    WrongStatus { number: String, status: SalesStatus },
    #[error("Quantity for {line} exceeds the available quantity")]
    OverQuantity { line: String },
    #[error("Amount exceeds the outstanding balance of {outstanding}")]
    OverPayment { outstanding: f64 },
    #[error("This quotation already has a sales order")]
    AlreadyOrdered,
    /// Someone else saved the document since it was loaded.
    #[error("Someone else changed this document.")]
    VersionConflict,
    #[error("Storage error: {0}")]
    Storage(String),
}

impl From<postgres::Error> for SalesError {
    fn from(error: postgres::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<StoreError> for SalesError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Postgres(error) => error.into(),
            StoreError::Corrupt(what) => Self::Storage(format!("Stored {what} breaks its rules.")),
        }
    }
}

impl From<SalesError> for CommandError {
    fn from(error: SalesError) -> Self {
        let (message, text) = (error.to_string(), MessageDto::from(error.message()));
        let conflict = |field: &str| CommandError::Conflict {
            field: field.to_owned(),
            message: message.clone(),
            text: text.clone(),
        };
        match &error {
            SalesError::Invalid { field, .. } => CommandError::Validation {
                field: (*field).to_owned(),
                message,
                text,
            },
            SalesError::NotFound => CommandError::NotFound { message, text },
            SalesError::WrongStatus { .. } | SalesError::AlreadyOrdered => conflict("status"),
            SalesError::OverQuantity { .. } => conflict("quantity"),
            SalesError::OverPayment { .. } => conflict("amount"),
            SalesError::VersionConflict => conflict("version"),
            SalesError::Storage(_) => CommandError::Database { message, text },
        }
    }
}

impl SalesError {
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::NotFound => Message::new("error.notFound")
                .with("entity", Message::new("error.label.salesDocument")),
            Self::WrongStatus { number, status } => Message::new("error.sales.wrongStatus")
                .with("number", number.as_str())
                .with("status", Message::new(status.message_key())),
            Self::OverQuantity { line } => {
                Message::new("error.sales.overQuantity").with("line", line.as_str())
            }
            Self::OverPayment { outstanding } => {
                Message::new("error.sales.overPayment").with("outstanding", *outstanding)
            }
            Self::AlreadyOrdered => Message::new("error.sales.alreadyOrdered"),
            Self::VersionConflict => Message::new("error.conflict"),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

pub(crate) fn invalid(field: &'static str, key: &'static str) -> SalesError {
    SalesError::Invalid {
        field,
        message: Message::new(key),
    }
}
