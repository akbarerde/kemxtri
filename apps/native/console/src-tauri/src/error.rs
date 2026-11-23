//! Errors returned to the frontend over IPC.

use kemxtri_projects::ProjectsError;
use serde::Serialize;

use crate::db::DbError;

/// A command failure, serialized as `{ kind, message }` plus `field` for
/// input errors. `message` is readable as-is in the UI.
#[derive(Debug, thiserror::Error, Serialize, specta::Type)]
#[serde(tag = "kind")]
pub enum CommandError {
    /// Storage failed.
    #[error("{message}")]
    Database { message: String },
    /// An input field breaks a rule.
    #[error("{message}")]
    Validation { field: String, message: String },
    /// The requested record does not exist (for example "Project not found").
    #[error("{message}")]
    NotFound { message: String },
    /// The input collides with an existing record.
    #[error("{message}")]
    Conflict { field: String, message: String },
}

impl CommandError {
    pub(crate) fn database(message: impl Into<String>) -> Self {
        Self::Database {
            message: message.into(),
        }
    }
}

impl From<DbError> for CommandError {
    fn from(error: DbError) -> Self {
        Self::database(error.to_string())
    }
}

impl From<ProjectsError> for CommandError {
    fn from(error: ProjectsError) -> Self {
        let message = error.to_string();
        match error {
            ProjectsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
            },
            ProjectsError::NotFound { .. } => Self::NotFound { message },
            ProjectsError::DuplicateWristbandName { .. } => Self::Conflict {
                field: "name".into(),
                message,
            },
            ProjectsError::Storage(_) => Self::Database { message },
        }
    }
}
