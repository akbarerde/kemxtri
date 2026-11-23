//! Errors returned by the [`Artworks`](super::facade::Artworks) facade.

use crate::domain::DomainError;

/// Why an artwork use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ArtworksError {
    /// The file is not acceptable artwork; `field` is always `"file"`.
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

    pub(crate) fn unreadable() -> Self {
        Self::invalid("This file is not a readable PDF.")
    }

    pub(crate) fn encrypted() -> Self {
        Self::invalid(
            "Password-protected PDFs are not supported. Export the artwork without a password.",
        )
    }
}

impl From<DomainError> for ArtworksError {
    fn from(error: DomainError) -> Self {
        Self::invalid(match error {
            DomainError::TooLarge { .. } => "Artwork files can be at most 50 MB.".to_owned(),
            DomainError::PageCount { count } => {
                format!("Artwork must be a single-page PDF. This file has {count} pages.")
            }
            DomainError::Rotated => {
                "Artwork pages must not be rotated. Export the artwork without page rotation."
                    .to_owned()
            }
            DomainError::TrimSize {
                width_mm,
                height_mm,
            } => format!(
                "Artwork must be 225 × 20 mm (trim box). This file is {width_mm:.2} × {height_mm:.2} mm."
            ),
            DomainError::FileName => "The file name must be 1 to 255 characters.".to_owned(),
        })
    }
}
