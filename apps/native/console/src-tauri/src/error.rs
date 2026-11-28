//! Errors returned to the frontend over IPC.

use kemxtri_artwork::ArtworksError;
use kemxtri_dataset::DatasetsError;
use kemxtri_engine::EngineError;
use kemxtri_export::ExportsError;
use kemxtri_inventory::InventoryError;
use kemxtri_merge::LayoutsError;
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
    /// The print engine could not compose or render (for example a preview).
    #[error("{message}")]
    Render { message: String },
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

impl From<ArtworksError> for CommandError {
    fn from(error: ArtworksError) -> Self {
        let message = error.to_string();
        match error {
            ArtworksError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
            },
            ArtworksError::Storage(_) => Self::Database { message },
        }
    }
}

impl From<DatasetsError> for CommandError {
    fn from(error: DatasetsError) -> Self {
        let message = error.to_string();
        match error {
            DatasetsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
            },
            DatasetsError::Locked { .. } => Self::Conflict {
                field: "locked".into(),
                message,
            },
            DatasetsError::Storage(_) => Self::Database { message },
        }
    }
}

impl From<ExportsError> for CommandError {
    fn from(error: ExportsError) -> Self {
        let message = error.to_string();
        match error {
            ExportsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
            },
            ExportsError::Storage(_) => Self::Database { message },
        }
    }
}

impl From<InventoryError> for CommandError {
    fn from(error: InventoryError) -> Self {
        let message = error.to_string();
        match error {
            InventoryError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
            },
            InventoryError::NotFound { .. } => Self::NotFound { message },
            InventoryError::Duplicate { .. } => Self::Conflict {
                field: "name".into(),
                message,
            },
            InventoryError::InvalidStockQuantity => Self::Validation {
                field: "quantity".into(),
                message,
            },
            InventoryError::DuplicateCategory
            | InventoryError::UnknownCategory
            | InventoryError::InvalidParentCategory
            | InventoryError::CategoryHasChildren { .. }
            | InventoryError::ReservedCategory
            | InventoryError::CategoryInUse { .. } => Self::Validation {
                field: "category".into(),
                message,
            },
            InventoryError::UnknownMaterial { .. } => Self::Validation {
                field: "material".into(),
                message,
            },
            InventoryError::InsufficientStock { .. } | InventoryError::StockOverflow => {
                Self::Conflict {
                    field: "quantity".into(),
                    message,
                }
            }
            InventoryError::ItemInStock { .. } | InventoryError::MaterialAllocated { .. } => {
                Self::Conflict {
                    field: "stock".into(),
                    message,
                }
            }
            InventoryError::Storage(_) => Self::Database { message },
        }
    }
}

impl From<LayoutsError> for CommandError {
    fn from(error: LayoutsError) -> Self {
        let message = error.to_string();
        match error {
            LayoutsError::Invalid { field, .. } => Self::Validation {
                field: field.into(),
                message,
            },
            LayoutsError::Storage(_) => Self::Database { message },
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
        let message = match error {
            // Artwork imported before rotated JPGs were refused.
            EngineError::RotatedImage => concat!(
                "The artwork JPG is stored rotated or mirrored. ",
                "Save it upright (without rotation) and choose it again."
            )
            .to_owned(),
            error => format!("Preview failed: {error}."),
        };
        Self::Render { message }
    }
}
