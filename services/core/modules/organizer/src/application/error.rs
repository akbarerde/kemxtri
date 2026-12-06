use kemxtri_kernel::message::Message;
use kemxtri_organizer_core::price::PriceError;
use kemxtri_postgres::error::{CommandError, MessageDto};

#[derive(Debug, thiserror::Error)]
pub enum OrganizerError {
    #[error("save a price draft before publishing")]
    NoDraft,
    #[error(transparent)]
    Price(#[from] PriceError),
    /// Someone else saved the draft since it was loaded.
    #[error("Someone else changed this price draft.")]
    VersionConflict,
    /// The profile breaks a length, required-field, language or postal-code rule.
    #[error("Check the profile fields.")]
    InvalidProfile,
    #[error("organizer storage error: {0}")]
    Storage(String),
}

impl OrganizerError {
    pub fn message(&self) -> Message {
        match self {
            Self::NoDraft => Message::new("error.organizer.noDraft"),
            Self::Price(error) => error.message(),
            Self::InvalidProfile => Message::new("error.organizer.invalidRequest"),
            Self::VersionConflict => Message::new("error.conflict"),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<postgres::Error> for OrganizerError {
    fn from(error: postgres::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<serde_json::Error> for OrganizerError {
    fn from(error: serde_json::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<OrganizerError> for CommandError {
    fn from(error: OrganizerError) -> Self {
        let (message, text) = (error.to_string(), MessageDto::from(error.message()));
        match error {
            OrganizerError::NoDraft | OrganizerError::Price(_) => CommandError::Validation {
                field: "table".to_owned(),
                message,
                text,
            },
            OrganizerError::InvalidProfile => CommandError::Validation {
                field: "profile".to_owned(),
                message,
                text,
            },
            OrganizerError::VersionConflict => CommandError::Conflict {
                field: "version".to_owned(),
                message,
                text,
            },
            OrganizerError::Storage(_) => CommandError::Database { message, text },
        }
    }
}
