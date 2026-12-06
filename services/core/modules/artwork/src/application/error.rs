//! Use-case errors.

use kemxtri_kernel::message::Message;

use super::ports::InspectFailure;
use crate::domain::DomainError;

/// Why an artwork use case failed; [`ArtworksError::message`] is what the
/// UI shows.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ArtworksError {
    /// The file is not acceptable artwork; `field` is `"file"` (or `"fit"`
    /// when a fit is missing or not allowed).
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    /// The database or the asset folder failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl ArtworksError {
    pub(crate) fn invalid(key: &'static str) -> Self {
        Self::Invalid {
            field: "file",
            message: Message::new(key),
        }
    }

    pub(crate) fn inspect(failure: InspectFailure) -> Self {
        Self::invalid(match failure {
            InspectFailure::Unsupported => "error.artwork.unsupported",
            InspectFailure::UnreadablePdf => "error.artwork.unreadablePdf",
            InspectFailure::Encrypted => "error.artwork.encrypted",
            InspectFailure::UnreadableImage => "error.artwork.unreadableImage",
            InspectFailure::RotatedImage => "error.artwork.rotatedImage",
            InspectFailure::ImageTooLarge => "error.artwork.imageTooLarge",
        })
    }

    /// What the UI shows, in its language.
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<DomainError> for ArtworksError {
    fn from(error: DomainError) -> Self {
        match error {
            DomainError::TooLarge => Self::invalid("error.artwork.tooLarge"),
            DomainError::PageCount { count } => Self::Invalid {
                field: "file",
                message: Message::new("error.artwork.pageCount").with("count", count),
            },
            DomainError::Rotated => Self::invalid("error.artwork.rotated"),
            DomainError::EmptyPage => Self::invalid("error.artwork.emptyPage"),
            DomainError::NeedsFit => Self::Invalid {
                field: "fit",
                message: Message::new("error.artwork.needsFit"),
            },
            DomainError::FileName => Self::invalid("error.artwork.fileName"),
        }
    }
}
