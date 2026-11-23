//! Errors returned to the frontend over IPC.

use serde::Serialize;

use crate::db::DbError;

/// A command failure, serialized as `{ kind, message }`.
#[derive(Debug, thiserror::Error, Serialize, specta::Type)]
#[serde(tag = "kind", content = "message")]
pub enum CommandError {
    #[error("database error: {0}")]
    Database(String),
}

impl From<DbError> for CommandError {
    fn from(error: DbError) -> Self {
        CommandError::Database(error.to_string())
    }
}
