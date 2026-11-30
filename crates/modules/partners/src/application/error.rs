//! Use-case errors and their message keys.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError, MessageDto};

use crate::domain::{DomainError, PAYMENT_TERMS_MAX};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PartnersError {
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    #[error("Code “{code}” is already used by a partner of this kind.")]
    DuplicateCode { code: String },
    #[error("Partner not found")]
    NotFound { id: String },
    #[error("Someone else changed this partner.")]
    VersionConflict,
    #[error("Storage error: {0}")]
    Storage(String),
}

impl PartnersError {
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::DuplicateCode { code } => {
                Message::new("error.partners.duplicateCode").with("code", code.as_str())
            }
            Self::NotFound { .. } => {
                Message::new("error.notFound").with("entity", Message::new("error.label.partner"))
            }
            Self::VersionConflict => Message::new("error.conflict"),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<DomainError> for PartnersError {
    fn from(error: DomainError) -> Self {
        let (field, message) = match error {
            DomainError::Empty { field } => (
                field,
                Message::new("error.required").with("field", label(field)),
            ),
            DomainError::TooLong { field, max } => (
                field,
                Message::new("error.tooLong")
                    .with("field", label(field))
                    .with("max", max),
            ),
            DomainError::InvalidEmail => (
                "email",
                Message::new("error.partners.invalidEmail").with("field", label("email")),
            ),
            DomainError::InvalidPaymentTerms => (
                "paymentTermsDays",
                Message::new("error.partners.paymentTerms").with("max", PAYMENT_TERMS_MAX),
            ),
        };
        Self::Invalid { field, message }
    }
}

impl From<postgres::Error> for PartnersError {
    fn from(error: postgres::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<PartnersError> for CommandError {
    fn from(error: PartnersError) -> Self {
        let (message, text) = (error.to_string(), MessageDto::from(error.message()));
        match error {
            PartnersError::Invalid { field, .. } => CommandError::Validation {
                field: field.into(),
                message,
                text,
            },
            PartnersError::DuplicateCode { .. } => CommandError::Conflict {
                field: "code".into(),
                message,
                text,
            },
            PartnersError::VersionConflict => CommandError::Conflict {
                field: "version".into(),
                message,
                text,
            },
            PartnersError::NotFound { .. } => CommandError::NotFound { message, text },
            PartnersError::Storage(_) => CommandError::Database { message, text },
        }
    }
}

fn label(field: &str) -> Message {
    Message::new(match field {
        "code" => "error.label.code",
        "name" => "error.label.name",
        "contactPerson" => "error.label.contactPerson",
        "phone" => "error.label.phone",
        "email" => "error.label.email",
        "address" => "error.label.address",
        "city" => "error.label.city",
        "taxId" => "error.label.taxId",
        "notes" => "error.label.notes",
        _ => "error.label.partner",
    })
}
