//! Errors returned by the [`Projects`](super::facade::Projects) facade.

use crate::domain::DomainError;

/// Why a projects use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProjectsError {
    /// An input field breaks a rule; `field` is `name`, `description`,
    /// `category` or `quantity`.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
    },
    /// No such `project` or `wristband`; also used for ids that are not
    /// UUIDs.
    #[error("{} not found", entity_label(entity))]
    NotFound { entity: &'static str, id: String },
    /// Another wristband in the same project already has this name,
    /// ignoring case and surrounding spaces.
    #[error("A wristband named “{name}” already exists in this project")]
    DuplicateWristbandName { name: String },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl From<DomainError> for ProjectsError {
    fn from(error: DomainError) -> Self {
        let (field, message) = match error {
            DomainError::Empty { field } => (field, format!("{} is required", field_label(field))),
            DomainError::TooLong { field, max } => (
                field,
                format!(
                    "{} must be at most {} characters",
                    field_label(field),
                    group_thousands(max as u64)
                ),
            ),
            DomainError::OutOfRange { field, min, max } => (
                field,
                format!(
                    "{} must be between {} and {}",
                    field_label(field),
                    group_thousands(min.into()),
                    group_thousands(max.into())
                ),
            ),
            DomainError::UnknownValue { field, value } => (
                field,
                format!("{} has an unknown value “{value}”", field_label(field)),
            ),
        };
        Self::Invalid { field, message }
    }
}

fn entity_label(entity: &str) -> &str {
    match entity {
        "project" => "Project",
        "wristband" => "Wristband",
        other => other,
    }
}

fn field_label(field: &str) -> &str {
    match field {
        "name" => "Name",
        "description" => "Description",
        "category" => "Category",
        "quantity" => "Quantity",
        "security_cut" => "Security cut",
        "status" => "Status",
        other => other,
    }
}

/// `100000` → `"100,000"`.
fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
