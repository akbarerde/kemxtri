//! Errors returned to the frontend over IPC.

use kemxtri_artwork::ArtworksError;
use kemxtri_dataset::DatasetsError;
use kemxtri_engine::EngineError;
use kemxtri_export::ExportsError;
use kemxtri_finance::FinanceError;
use kemxtri_inventory::InventoryError;
use kemxtri_kernel::message::Message;
use kemxtri_merge::LayoutsError;
use kemxtri_organizer::OrganizerError;
use kemxtri_partners::PartnersError;
use kemxtri_postgres::error::CommandError as SharedCommandError;
pub use kemxtri_postgres::error::MessageDto;
use kemxtri_projects::ProjectsError;
use kemxtri_purchasing::PurchasingError;
use kemxtri_sales::SalesError;
use serde::Serialize;

use crate::db::DbError;

// The local wrapper keeps Console's module error conversions under Rust's orphan rules.
#[derive(Debug, thiserror::Error, Serialize)]
#[error(transparent)]
#[serde(transparent)]
pub struct CommandError(#[from] SharedCommandError);

impl specta::Type for CommandError {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        SharedCommandError::definition(types)
    }
}

impl CommandError {
    pub(crate) fn database(detail: impl Into<String>) -> Self {
        SharedCommandError::database(detail).into()
    }

    pub(crate) fn validation(field: &str, text: Message) -> Self {
        SharedCommandError::validation(field, text).into()
    }

    pub(crate) fn conflict(field: &str, text: Message) -> Self {
        SharedCommandError::conflict(field, text).into()
    }

    pub(crate) fn not_found(text: Message) -> Self {
        SharedCommandError::not_found(text).into()
    }

    pub(crate) fn render(text: Message) -> Self {
        SharedCommandError::render(text).into()
    }

    pub(crate) fn failed(key: &'static str, error: impl std::fmt::Display) -> Self {
        SharedCommandError::failed(key, error).into()
    }

    pub(crate) fn file_io(error: impl std::fmt::Display) -> Self {
        SharedCommandError::file_io(error).into()
    }
}

/// `(message, text)` of a module error: its English text, and what the UI
/// shows.
macro_rules! described {
    ($error:expr) => {
        ($error.to_string(), MessageDto::from($error.message()))
    };
}

impl From<DbError> for CommandError {
    fn from(error: DbError) -> Self {
        let text = match &error {
            DbError::NewerData => Message::new("error.newerData"),
            other => Message::new("error.database").with("detail", other.to_string()),
        };
        SharedCommandError::Database {
            message: error.to_string(),
            text: text.into(),
        }
        .into()
    }
}

impl From<OrganizerError> for CommandError {
    fn from(error: OrganizerError) -> Self {
        match error {
            OrganizerError::ServerUrl => Self::validation("serverUrl", error.message()),
            OrganizerError::Token => Self::validation("token", error.message()),
            OrganizerError::NoDraft => Self::validation("table", error.message()),
            OrganizerError::Price(_) => Self::validation("table", error.message()),
            OrganizerError::Storage(_) => {
                let (message, text) = described!(error);
                SharedCommandError::Database { message, text }.into()
            }
        }
    }
}

impl From<ProjectsError> for CommandError {
    fn from(error: ProjectsError) -> Self {
        let (message, text) = described!(error);
        match error {
            ProjectsError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            ProjectsError::NotFound { .. } => SharedCommandError::NotFound { message, text }.into(),
            ProjectsError::DuplicateWristbandName { .. } => SharedCommandError::Conflict {
                field: "name".into(),
                message,
                text,
            }
            .into(),
            ProjectsError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<ArtworksError> for CommandError {
    fn from(error: ArtworksError) -> Self {
        let (message, text) = described!(error);
        match error {
            ArtworksError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            ArtworksError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<DatasetsError> for CommandError {
    fn from(error: DatasetsError) -> Self {
        let (message, text) = described!(error);
        match error {
            DatasetsError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            DatasetsError::Locked { .. } => SharedCommandError::Conflict {
                field: "locked".into(),
                message,
                text,
            }
            .into(),
            DatasetsError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<ExportsError> for CommandError {
    fn from(error: ExportsError) -> Self {
        let (message, text) = described!(error);
        match error {
            ExportsError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            ExportsError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<InventoryError> for CommandError {
    fn from(error: InventoryError) -> Self {
        let (message, text) = described!(error);
        let field = |field: &str| field.to_owned();
        match error {
            InventoryError::Invalid { field: f, .. } => SharedCommandError::Validation {
                field: field(f),
                message,
                text,
            }
            .into(),
            InventoryError::NotFound { .. } => {
                SharedCommandError::NotFound { message, text }.into()
            }
            InventoryError::Duplicate { .. } => SharedCommandError::Conflict {
                field: field("name"),
                message,
                text,
            }
            .into(),
            InventoryError::InvalidStockQuantity => SharedCommandError::Validation {
                field: field("quantity"),
                message,
                text,
            }
            .into(),
            InventoryError::DuplicateCategory
            | InventoryError::UnknownCategory
            | InventoryError::InvalidParentCategory
            | InventoryError::CategoryHasChildren { .. }
            | InventoryError::ReservedCategory
            | InventoryError::CategoryInUse { .. } => SharedCommandError::Validation {
                field: field("category"),
                message,
                text,
            }
            .into(),
            InventoryError::DuplicateCode { .. } => SharedCommandError::Conflict {
                field: field("code"),
                message,
                text,
            }
            .into(),
            InventoryError::ShortStock { .. } => SharedCommandError::Conflict {
                field: field("material"),
                message,
                text,
            }
            .into(),
            InventoryError::OpnamePosted => SharedCommandError::Conflict {
                field: field("opname"),
                message,
                text,
            }
            .into(),
            InventoryError::OpnameNotFound => SharedCommandError::NotFound { message, text }.into(),
            InventoryError::InsufficientStock { .. }
            | InventoryError::ReceiptValueMismatch
            | InventoryError::StockOverflow => SharedCommandError::Conflict {
                field: field("quantity"),
                message,
                text,
            }
            .into(),
            InventoryError::ItemInStock { .. } | InventoryError::ItemReserved { .. } => {
                SharedCommandError::Conflict {
                    field: field("stock"),
                    message,
                    text,
                }
                .into()
            }
            InventoryError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<PartnersError> for CommandError {
    fn from(error: PartnersError) -> Self {
        let (message, text) = described!(error);
        match error {
            PartnersError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            PartnersError::DuplicateCode { .. } => SharedCommandError::Conflict {
                field: "code".into(),
                message,
                text,
            }
            .into(),
            PartnersError::NotFound { .. } => SharedCommandError::NotFound { message, text }.into(),
            PartnersError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<FinanceError> for CommandError {
    fn from(error: FinanceError) -> Self {
        let (message, text) = described!(error);
        match error {
            FinanceError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            FinanceError::DuplicateCode(_) => SharedCommandError::Conflict {
                field: "code".into(),
                message,
                text,
            }
            .into(),
            FinanceError::Rule(_) => SharedCommandError::Conflict {
                field: "finance".into(),
                message,
                text,
            }
            .into(),
            FinanceError::NotFound(_) => SharedCommandError::NotFound { message, text }.into(),
            FinanceError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<PurchasingError> for CommandError {
    fn from(error: PurchasingError) -> Self {
        let (message, text) = described!(error);
        match error {
            PurchasingError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            PurchasingError::Conflict { field, .. } => SharedCommandError::Conflict {
                field: field.into(),
                message,
                text,
            }
            .into(),
            PurchasingError::NotFound => SharedCommandError::NotFound { message, text }.into(),
            PurchasingError::Storage(_) => SharedCommandError::Database { message, text }.into(),
        }
    }
}

impl From<SalesError> for CommandError {
    fn from(error: SalesError) -> Self {
        match &error {
            SalesError::Invalid { field, .. } => Self::validation(field, error.message()),
            SalesError::NotFound => Self::not_found(error.message()),
            SalesError::WrongStatus { .. } | SalesError::AlreadyOrdered => {
                Self::conflict("status", error.message())
            }
            SalesError::OverQuantity { .. } => Self::conflict("quantity", error.message()),
            SalesError::OverPayment { .. } => Self::conflict("amount", error.message()),
            SalesError::Storage(_) => {
                let (message, text) = described!(error);
                SharedCommandError::Database { message, text }.into()
            }
        }
    }
}

impl From<LayoutsError> for CommandError {
    fn from(error: LayoutsError) -> Self {
        let (message, text) = described!(error);
        match error {
            LayoutsError::Invalid { field, .. } => SharedCommandError::Validation {
                field: field.into(),
                message,
                text,
            }
            .into(),
            LayoutsError::Storage(_) => SharedCommandError::Database { message, text }.into(),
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
