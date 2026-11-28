use kemxtri_kernel::message::Message;

#[derive(Debug, thiserror::Error)]
pub enum FinanceError {
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    #[error("{0}")]
    Rule(&'static str),
    #[error("Account code already exists: {0}")]
    DuplicateCode(String),
    #[error("Finance record not found: {0}")]
    NotFound(&'static str),
    #[error("Storage error: {0}")]
    Storage(#[from] rusqlite::Error),
}

impl FinanceError {
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::Rule(key) | Self::NotFound(key) => Message::new(key),
            Self::DuplicateCode(code) => {
                Message::new("error.finance.duplicateCode").with("code", code.as_str())
            }
            Self::Storage(error) => {
                Message::new("error.finance.storage").with("detail", error.to_string())
            }
        }
    }
}
