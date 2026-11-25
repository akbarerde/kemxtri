//! Use-case errors.

use super::ports::InspectFailure;
use crate::domain::DomainError;

/// Why an artwork use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ArtworksError {
    /// The file is not acceptable artwork; `field` is `"file"` (or `"fit"`
    /// when a fit is missing or not allowed).
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// The database or the asset folder failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl ArtworksError {
    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid {
            field: "file",
            message: message.into(),
        }
    }

    pub(crate) fn inspect(failure: InspectFailure) -> Self {
        Self::invalid(match failure {
            InspectFailure::Unsupported => "Choose a PDF, PNG or JPG file.",
            InspectFailure::UnreadablePdf => "This file is not a readable PDF.",
            InspectFailure::Encrypted => {
                "Password-protected PDFs are not supported. Export the artwork without a password."
            }
            InspectFailure::UnreadableImage => {
                "This image can't be read. Save it again as a PNG or a standard JPG."
            }
            InspectFailure::RotatedImage => {
                "This JPG is stored rotated or mirrored. Save it upright (without rotation) and choose it again."
            }
            InspectFailure::ImageTooLarge => {
                "This image has too many pixels. Save it smaller: 225 × 20 mm at 300 dpi is 2,657 × 236 px."
            }
        })
    }
}

impl From<DomainError> for ArtworksError {
    fn from(error: DomainError) -> Self {
        match error {
            DomainError::TooLarge => Self::invalid("Artwork files can be at most 5 MB."),
            DomainError::PageCount { count } => Self::invalid(format!(
                "Artwork must be a single-page PDF. This file has {count} pages."
            )),
            DomainError::Rotated => Self::invalid(
                "Artwork pages must not be rotated. Export the artwork without page rotation.",
            ),
            DomainError::EmptyPage => Self::invalid("This artwork has no size."),
            DomainError::NeedsFit => Self::Invalid {
                field: "fit",
                message: "Choose Fill or Fit: this artwork is not 225 × 20 mm.".to_owned(),
            },
            DomainError::FileName => Self::invalid("The file name must be 1 to 255 characters."),
        }
    }
}
