use kemxtri_kernel::message::Message;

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
    #[error("Storage error: {0}")]
    Storage(#[from] rusqlite::Error),
}

impl PurchasingError {
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } | Self::Conflict { message, .. } => message.clone(),
            Self::NotFound => Message::new("error.purchasing.notFound"),
            Self::Storage(error) => Message::new("error.storage").with("detail", error.to_string()),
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
