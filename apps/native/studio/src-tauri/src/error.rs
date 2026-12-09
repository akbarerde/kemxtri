//! Errors returned to the frontend over IPC.
//!
//! The shape mirrors the old shared server error (`{ kind, message, text }`
//! plus `field` for input errors) so the frontend's handling is unchanged:
//! `text` is a key into the UI message catalog with its slot values, shown
//! in the UI language; `message` is English for logs and the fallback.

use std::collections::BTreeMap;

use kemxtri_artwork::ArtworksError;
use kemxtri_dataset::DatasetsError;
use kemxtri_engine::EngineError;
use kemxtri_export::ExportsError;
use kemxtri_kernel::message::{Message, Param};
use kemxtri_merge::LayoutsError;
use kemxtri_project_file::ExportError;
use kemxtri_projects::ProjectsError;
use serde::Serialize;

use crate::db::DbError;

/// A command failure, serialized as `{ kind, message, text }` plus `field`
/// for input errors.
#[derive(Debug, thiserror::Error, Serialize, Clone, PartialEq, specta::Type)]
#[serde(tag = "kind")]
pub enum CommandError {
    /// Storage failed.
    #[error("{message}")]
    Database { message: String, text: MessageDto },
    /// An input field breaks a rule.
    #[error("{message}")]
    Validation {
        field: String,
        message: String,
        text: MessageDto,
    },
    /// The requested record does not exist (for example "Project not found").
    #[error("{message}")]
    NotFound { message: String, text: MessageDto },
    /// The input collides with an existing record.
    #[error("{message}")]
    Conflict {
        field: String,
        message: String,
        text: MessageDto,
    },
    /// The caller has no valid session. (Kept for wire-shape compatibility;
    /// offline Studio has no sessions and never produces it.)
    #[error("{message}")]
    Unauthorized { message: String, text: MessageDto },
    /// The caller lacks permission. (Kept for wire-shape compatibility;
    /// offline Studio has no accounts and never produces it.)
    #[error("{message}")]
    Forbidden { message: String, text: MessageDto },
    /// The print engine could not compose or render (for example a preview).
    #[error("{message}")]
    Render { message: String, text: MessageDto },
}

/// A [`Message`] for the UI: a catalog key and the values of its slots.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct MessageDto {
    pub key: String,
    pub params: BTreeMap<String, ParamDto>,
}

/// One slot's value: shown as is, a number for the UI's locale, or another
/// message translated in turn.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum ParamDto {
    Text(String),
    Number(f64),
    Message(MessageDto),
}

impl From<Message> for MessageDto {
    fn from(message: Message) -> Self {
        Self {
            key: message.key.to_owned(),
            params: message
                .params
                .into_iter()
                .map(|(name, value)| {
                    let value = match value {
                        Param::Text(text) => ParamDto::Text(text),
                        Param::Number(n) => ParamDto::Number(n),
                        Param::Message(m) => ParamDto::Message(m.into()),
                    };
                    (name.to_owned(), value)
                })
                .collect(),
        }
    }
}

/// `(message, text)` of a command error built from `text` alone.
fn parts(text: Message) -> (String, MessageDto) {
    (text.to_string(), text.into())
}

impl CommandError {
    pub(crate) fn database(detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self::Database {
            text: Message::new("error.database")
                .with("detail", detail.as_str())
                .into(),
            message: detail,
        }
    }

    pub(crate) fn validation(field: &str, text: Message) -> Self {
        let (message, text) = parts(text);
        Self::Validation {
            field: field.into(),
            message,
            text,
        }
    }

    pub(crate) fn conflict(field: &str, text: Message) -> Self {
        let (message, text) = parts(text);
        Self::Conflict {
            field: field.into(),
            message,
            text,
        }
    }

    pub(crate) fn not_found(text: Message) -> Self {
        let (message, text) = parts(text);
        Self::NotFound { message, text }
    }

    pub(crate) fn render(text: Message) -> Self {
        let (message, text) = parts(text);
        Self::Render { message, text }
    }

    /// A background task that failed: `key` has a `{reason}` slot.
    pub(crate) fn failed(key: &'static str, error: impl std::fmt::Display) -> Self {
        Self::render(Message::new(key).with("reason", error.to_string()))
    }

    pub(crate) fn file_io(error: impl std::fmt::Display) -> Self {
        let detail = error.to_string();
        Self::Database {
            text: Message::new("error.fileIo")
                .with("detail", detail.as_str())
                .into(),
            message: format!("A file couldn't be read or written: {detail}"),
        }
    }
}

/// `(message, text)` of a module error: its English text, and what the UI
/// shows.
macro_rules! described {
    ($error:expr) => {
        ($error.to_string(), MessageDto::from($error.message()))
    };
}

impl From<ExportError> for CommandError {
    fn from(error: ExportError) -> Self {
        match error {
            ExportError::Db(error) => error.into(),
            ExportError::Projects(error) => error.into(),
            ExportError::Artwork(error) => error.into(),
            ExportError::File(detail) => Self::file_io(detail),
        }
    }
}

impl From<DbError> for CommandError {
    fn from(error: DbError) -> Self {
        let text = match &error {
            DbError::NewerData => Message::new("error.newerData"),
            other => Message::new("error.database").with("detail", other.to_string()),
        };
        Self::Database {
            message: error.to_string(),
            text: text.into(),
        }
    }
}

impl From<ProjectsError> for CommandError {
    fn from(error: ProjectsError) -> Self {
        let (message, text) = described!(error);
        match error {
            ProjectsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
                text,
            },
            ProjectsError::NotFound { .. } => Self::NotFound { message, text },
            ProjectsError::DuplicateWristbandName { .. } => Self::Conflict {
                field: "name".into(),
                message,
                text,
            },
            ProjectsError::Storage(_) => Self::Database { message, text },
        }
    }
}

impl From<ArtworksError> for CommandError {
    fn from(error: ArtworksError) -> Self {
        let (message, text) = described!(error);
        match error {
            ArtworksError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
                text,
            },
            ArtworksError::Storage(_) => Self::Database { message, text },
        }
    }
}

impl From<DatasetsError> for CommandError {
    fn from(error: DatasetsError) -> Self {
        let (message, text) = described!(error);
        match error {
            DatasetsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
                text,
            },
            DatasetsError::Locked { .. } => Self::Conflict {
                field: "locked".into(),
                message,
                text,
            },
            DatasetsError::Storage(_) => Self::Database { message, text },
        }
    }
}

impl From<ExportsError> for CommandError {
    fn from(error: ExportsError) -> Self {
        let (message, text) = described!(error);
        match error {
            ExportsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
                text,
            },
            ExportsError::Storage(_) => Self::Database { message, text },
        }
    }
}

impl From<LayoutsError> for CommandError {
    fn from(error: LayoutsError) -> Self {
        let (message, text) = described!(error);
        match error {
            LayoutsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
                text,
            },
            LayoutsError::Storage(_) => Self::Database { message, text },
        }
    }
}

impl From<rusqlite::Error> for CommandError {
    fn from(error: rusqlite::Error) -> Self {
        Self::database(error.to_string())
    }
}

impl From<EngineError> for CommandError {
    fn from(error: EngineError) -> Self {
        match error {
            // Artwork imported before rotated JPGs were refused.
            EngineError::RotatedImage => Self::render(Message::new("error.artwork.rotatedStored")),
            error => Self::render(
                Message::new("error.canvas.previewFailed").with("reason", error.message()),
            ),
        }
    }
}
