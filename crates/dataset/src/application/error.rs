//! Use-case errors.

use kemxtri_kernel::message::Message;

use crate::domain::DomainError;

/// Why a dataset use case failed; [`DatasetsError::message`] is what the UI
/// shows.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DatasetsError {
    /// An input breaks a rule. `field` is `columns`, `quantity` or `file`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    /// The wristband is locked, so `what` can't change.
    #[error("This wristband is locked, so its {what} can't change. Unlock it first.")]
    Locked { what: Locked },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl DatasetsError {
    pub(crate) fn invalid(field: &'static str, message: Message) -> Self {
        Self::Invalid { field, message }
    }

    pub(crate) fn domain(field: &'static str) -> impl Fn(DomainError) -> Self {
        move |error| Self::invalid(field, error.message())
    }

    /// What the UI shows, in its language.
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::Locked { what } => Message::new("error.data.locked").with(
                "what",
                Message::new(match what {
                    Locked::Data => "error.label.lockedData",
                    Locked::Quantity => "error.label.lockedQuantity",
                    Locked::SecurityCut => "error.label.lockedSecurityCut",
                    Locked::Material => "error.label.material",
                    Locked::Artwork => "error.label.lockedArtwork",
                    Locked::Canvas => "error.label.lockedCanvas",
                }),
            ),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

/// What a lock keeps from changing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locked {
    Data,
    Quantity,
    SecurityCut,
    Material,
    Artwork,
    Canvas,
}

impl std::fmt::Display for Locked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Data => "data",
            Self::Quantity => "quantity",
            Self::SecurityCut => "security cut",
            Self::Material => "material",
            Self::Artwork => "artwork",
            Self::Canvas => "canvas",
        })
    }
}

impl From<String> for DatasetsError {
    fn from(message: String) -> Self {
        Self::Storage(message)
    }
}
