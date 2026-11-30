//! The command error shared by the server and Console.

use std::collections::BTreeMap;

use kemxtri_kernel::message::{Message, Param};
use serde::Serialize;

/// A command failure, serialized as `{ kind, message, text }` plus `field`
/// for input errors. The UI shows `text` (a key into its message catalog,
/// `lib/i18n/en/errors.ts`, with its values) in its language; `message` is
/// English (or the key) for logs and the fallback.
#[derive(Debug, thiserror::Error, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
    /// The caller has no valid session.
    #[error("{message}")]
    Unauthorized { message: String, text: MessageDto },
    /// The caller lacks permission.
    #[error("{message}")]
    Forbidden { message: String, text: MessageDto },
    /// The print engine could not compose or render (for example a preview).
    #[error("{message}")]
    Render { message: String, text: MessageDto },
}

/// A [`Message`] for the UI: a catalog key and the values of its slots.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct MessageDto {
    pub key: String,
    pub params: BTreeMap<String, ParamDto>,
}

/// One slot's value: shown as is, a number for the UI's locale, or another
/// message translated in turn.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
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
    /// Storage failed; `detail` is the library's own text.
    pub fn database(detail: impl Into<String>) -> Self {
        let detail = detail.into();
        Self::Database {
            text: Message::new("error.database")
                .with("detail", detail.as_str())
                .into(),
            message: detail,
        }
    }

    pub fn validation(field: &str, text: Message) -> Self {
        let (message, text) = parts(text);
        Self::Validation {
            field: field.into(),
            message,
            text,
        }
    }

    pub fn conflict(field: &str, text: Message) -> Self {
        let (message, text) = parts(text);
        Self::Conflict {
            field: field.into(),
            message,
            text,
        }
    }

    pub fn not_found(text: Message) -> Self {
        let (message, text) = parts(text);
        Self::NotFound { message, text }
    }

    pub fn signed_out() -> Self {
        Self::Unauthorized {
            message: "Sign in to continue.".into(),
            text: Message::new("error.auth.signedOut").into(),
        }
    }

    pub fn forbidden() -> Self {
        Self::Forbidden {
            message: "Your account cannot perform this action.".into(),
            text: Message::new("error.auth.forbidden").into(),
        }
    }

    pub fn render(text: Message) -> Self {
        let (message, text) = parts(text);
        Self::Render { message, text }
    }

    /// A background task that failed: `key` has a `{reason}` slot.
    pub fn failed(key: &'static str, error: impl std::fmt::Display) -> Self {
        Self::render(Message::new(key).with("reason", error.to_string()))
    }

    /// A file couldn't be read or written; `error` is the system's text.
    pub fn file_io(error: impl std::fmt::Display) -> Self {
        let detail = error.to_string();
        Self::Database {
            text: Message::new("error.fileIo")
                .with("detail", detail.as_str())
                .into(),
            message: format!("A file couldn't be read or written: {detail}"),
        }
    }
}

impl CommandError {
    pub fn storage_failure(error: impl std::fmt::Display) -> Self {
        eprintln!("PostgreSQL operation failed: {error}");
        Self::database("PostgreSQL could not complete the operation.")
    }
}

impl From<postgres::Error> for CommandError {
    fn from(error: postgres::Error) -> Self {
        Self::storage_failure(error)
    }
}

impl From<crate::DbError> for CommandError {
    fn from(error: crate::DbError) -> Self {
        match error {
            crate::DbError::NewerData { .. } => Self::Database {
                message: error.to_string(),
                text: Message::new("error.newerData").into(),
            },
            error => Self::storage_failure(error),
        }
    }
}
