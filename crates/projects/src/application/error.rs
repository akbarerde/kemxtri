//! Errors returned by the [`Projects`](super::facade::Projects) facade.

use kemxtri_kernel::message::Message;

use crate::domain::DomainError;

/// Why a projects use case failed; [`ProjectsError::message`] is what the
/// UI shows. The English text is for logs.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProjectsError {
    /// An input field breaks a rule; `field` is `name`, `description`,
    /// `category`, `material`, `quantity`, `security_cut` or `status`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    /// No such `project` or `wristband`; also used for ids that are not
    /// UUIDs.
    #[error("{entity} not found")]
    NotFound { entity: &'static str, id: String },
    /// Another wristband in the same project already has this name,
    /// ignoring case and surrounding spaces.
    #[error("A wristband named “{name}” already exists in this project")]
    DuplicateWristbandName { name: String },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl ProjectsError {
    /// What the UI shows, in its language.
    pub fn message(&self) -> Message {
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::NotFound { entity, .. } => Message::new("error.notFound").with(
                "entity",
                Message::new(if *entity == "project" {
                    "error.label.project"
                } else {
                    "error.label.wristband"
                }),
            ),
            Self::DuplicateWristbandName { name } => {
                Message::new("error.duplicateWristband").with("name", name.as_str())
            }
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<DomainError> for ProjectsError {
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
            DomainError::OutOfRange { field, min, max } => (
                field,
                Message::new("error.outOfRange")
                    .with("field", label(field))
                    .with("min", min)
                    .with("max", max),
            ),
            DomainError::UnknownValue { field, value } => (
                field,
                Message::new("error.unknownValue")
                    .with("field", label(field))
                    .with("value", value),
            ),
        };
        Self::Invalid { field, message }
    }
}

fn label(field: &str) -> Message {
    Message::new(match field {
        "name" => "error.label.name",
        "description" => "error.label.description",
        "category" => "error.label.category",
        "material" => "error.label.material",
        "quantity" => "error.label.quantity",
        "security_cut" => "error.label.securityCut",
        "status" => "error.label.status",
        // A field without a label of its own yet.
        _ => "error.label.wristband",
    })
}
