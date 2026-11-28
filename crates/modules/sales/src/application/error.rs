//! Sales failures and bilingual message keys.

use kemxtri_kernel::message::Message;

use super::dto::SalesStatus;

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
    #[error("Storage error: {0}")]
    Storage(#[from] rusqlite::Error),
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
            Self::Storage(detail) => {
                Message::new("error.storage").with("detail", detail.to_string())
            }
        }
    }
}

pub(crate) fn invalid(field: &'static str, key: &'static str) -> SalesError {
    SalesError::Invalid {
        field,
        message: Message::new(key),
    }
}
