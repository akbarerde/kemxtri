use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError, MessageDto};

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
    /// Someone else saved the record since it was loaded.
    #[error("Someone else changed this record.")]
    VersionConflict,
    #[error("Storage error: {0}")]
    Storage(String),
}

impl From<postgres::Error> for FinanceError {
    fn from(error: postgres::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<FinanceError> for CommandError {
    fn from(error: FinanceError) -> Self {
        let (message, text) = (error.to_string(), MessageDto::from(error.message()));
        match error {
            FinanceError::Invalid { field, .. } => CommandError::Validation {
                field: field.to_owned(),
                message,
                text,
            },
            FinanceError::DuplicateCode(_) => CommandError::Conflict {
                field: "code".to_owned(),
                message,
                text,
            },
            FinanceError::Rule(_) => CommandError::Conflict {
                field: "finance".to_owned(),
                message,
                text,
            },
            FinanceError::VersionConflict => CommandError::Conflict {
                field: "version".to_owned(),
                message,
                text,
            },
            FinanceError::NotFound(_) => CommandError::NotFound { message, text },
            FinanceError::Storage(_) => CommandError::Database { message, text },
        }
    }
}

impl FinanceError {
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::Rule(key) | Self::NotFound(key) => Message::new(key),
            Self::DuplicateCode(code) => {
                Message::new("error.finance.duplicateCode").with("code", code.as_str())
            }
            Self::VersionConflict => Message::new("error.conflict"),
            Self::Storage(error) => {
                Message::new("error.finance.storage").with("detail", error.as_str())
            }
        }
    }
}
