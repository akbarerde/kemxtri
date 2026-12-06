//! Use-case errors.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::error::{CommandError, MessageDto};

use crate::domain::DomainError;
use crate::infrastructure::postgres::StoreError;

/// Why an inventory use case failed; [`InventoryError::message`] is what the
/// UI shows. The English text is for logs.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum InventoryError {
    /// An input field breaks a rule.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: Message,
    },
    /// No such item; also used for ids that are not UUIDs.
    #[error("Item not found")]
    NotFound { id: String },
    /// The category already has an item with this name, ignoring case.
    #[error("“{name}” is already in {category}.")]
    Duplicate { name: String, category: String },
    #[error("This category already exists.")]
    DuplicateCategory,
    #[error("Choose an existing category.")]
    UnknownCategory,
    #[error("Choose a main category as the parent.")]
    InvalidParentCategory,
    #[error("Remove the subcategories of “{name}” before deleting it.")]
    CategoryHasChildren { name: String },
    #[error("The Material category name is reserved for wristband materials.")]
    ReservedCategory,
    #[error("Move the items out of “{name}” before deleting the category.")]
    CategoryInUse { name: String },
    #[error("The code “{code}” is already used by another item.")]
    DuplicateCode { code: String },
    /// Wristbands still to print reserve the item (or items of the
    /// category): its name, its Material membership and the item itself
    /// must stay as they are.
    #[error("{wristbands} wristbands reserve “{name}”.")]
    ItemReserved { name: String, wristbands: u32 },
    #[error("Enter a quantity greater than zero.")]
    InvalidStockQuantity,
    #[error("Only {available} in stock.")]
    InsufficientStock { available: f64 },
    #[error("The remaining stock value cannot cover an exact receipt reversal.")]
    ReceiptValueMismatch,
    /// Generate needs more sheets than are on hand.
    #[error("{name}: {needed} sheets needed, {on_hand} in stock.")]
    ShortStock {
        name: String,
        needed: f64,
        on_hand: f64,
    },
    #[error("This opname is posted and can no longer change.")]
    OpnamePosted,
    #[error("Opname not found")]
    OpnameNotFound,
    #[error("This movement exceeds the maximum stock for this item.")]
    StockOverflow,
    /// Someone else saved the record since it was loaded.
    #[error("Someone else changed this record.")]
    VersionConflict,
    #[error("Record a stock-out for the remaining quantity of “{name}” before deleting it.")]
    ItemInStock { name: String },
    /// The database failed.
    #[error("Storage error: {0}")]
    Storage(String),
}

impl InventoryError {
    /// What the UI shows, in its language.
    pub fn message(&self) -> Message {
        let named = |key: &'static str, name: &str| Message::new(key).with("name", name);
        match self {
            Self::Invalid { message, .. } => message.clone(),
            Self::NotFound { .. } => {
                Message::new("error.notFound").with("entity", Message::new("error.label.item"))
            }
            Self::Duplicate { name, category } => Message::new("error.inventory.duplicate")
                .with("name", name.as_str())
                .with("category", category.as_str()),
            Self::DuplicateCategory => Message::new("error.inventory.duplicateCategory"),
            Self::UnknownCategory => Message::new("error.inventory.unknownCategory"),
            Self::InvalidParentCategory => Message::new("error.inventory.invalidParent"),
            Self::CategoryHasChildren { name } => {
                named("error.inventory.categoryHasChildren", name)
            }
            Self::ReservedCategory => Message::new("error.inventory.reservedCategory"),
            Self::CategoryInUse { name } => named("error.inventory.categoryInUse", name),
            Self::DuplicateCode { code } => {
                Message::new("error.inventory.duplicateCode").with("code", code.as_str())
            }
            Self::ItemReserved { name, wristbands } => {
                named("error.inventory.itemReserved", name).with("count", *wristbands)
            }
            Self::InvalidStockQuantity => Message::new("error.inventory.invalidStockQuantity"),
            Self::InsufficientStock { available } => {
                Message::new("error.inventory.insufficientStock").with("available", *available)
            }
            Self::ReceiptValueMismatch => Message::new("error.inventory.receiptValueMismatch"),
            Self::ShortStock {
                name,
                needed,
                on_hand,
            } => named("error.inventory.shortStock", name)
                .with("needed", *needed)
                .with("onHand", *on_hand),
            Self::OpnamePosted => Message::new("error.inventory.opnamePosted"),
            Self::OpnameNotFound => {
                Message::new("error.notFound").with("entity", Message::new("error.label.opname"))
            }
            Self::StockOverflow => Message::new("error.inventory.stockOverflow"),
            Self::VersionConflict => Message::new("error.conflict"),
            Self::ItemInStock { name } => named("error.inventory.itemInStock", name),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<DomainError> for InventoryError {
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
            DomainError::Quantity { field, whole } => (
                field,
                Message::new(if whole {
                    "error.inventory.wholeQuantity"
                } else {
                    "error.inventory.decimalQuantity"
                })
                .with("field", label(field)),
            ),
            DomainError::Money { field } => (
                field,
                Message::new("error.inventory.invalidMoney").with("field", label(field)),
            ),
        };
        Self::Invalid { field, message }
    }
}

impl From<postgres::Error> for InventoryError {
    fn from(error: postgres::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<StoreError> for InventoryError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Postgres(error) => error.into(),
            StoreError::Corrupt(what) => Self::Storage(format!("Stored {what} breaks its rules.")),
        }
    }
}

impl From<InventoryError> for CommandError {
    fn from(error: InventoryError) -> Self {
        let (message, text) = (error.to_string(), MessageDto::from(error.message()));
        let validation = |field: &str| CommandError::Validation {
            field: field.to_owned(),
            message: message.clone(),
            text: text.clone(),
        };
        let conflict = |field: &str| CommandError::Conflict {
            field: field.to_owned(),
            message: message.clone(),
            text: text.clone(),
        };
        match &error {
            InventoryError::Invalid { field, .. } => validation(field),
            InventoryError::NotFound { .. } | InventoryError::OpnameNotFound => {
                CommandError::NotFound { message, text }
            }
            InventoryError::Duplicate { .. } => conflict("name"),
            InventoryError::InvalidStockQuantity => validation("quantity"),
            InventoryError::DuplicateCategory
            | InventoryError::UnknownCategory
            | InventoryError::InvalidParentCategory
            | InventoryError::CategoryHasChildren { .. }
            | InventoryError::ReservedCategory
            | InventoryError::CategoryInUse { .. } => validation("category"),
            InventoryError::DuplicateCode { .. } => conflict("code"),
            InventoryError::ShortStock { .. } => conflict("material"),
            InventoryError::OpnamePosted => conflict("opname"),
            InventoryError::InsufficientStock { .. }
            | InventoryError::ReceiptValueMismatch
            | InventoryError::StockOverflow => conflict("quantity"),
            InventoryError::ItemInStock { .. } | InventoryError::ItemReserved { .. } => {
                conflict("stock")
            }
            InventoryError::VersionConflict => conflict("version"),
            InventoryError::Storage(_) => CommandError::Database { message, text },
        }
    }
}

fn label(field: &str) -> Message {
    Message::new(match field {
        "name" => "error.label.name",
        "category" => "error.label.category",
        "description" => "error.label.description",
        "note" => "error.label.note",
        "uom" => "error.label.uom",
        "specifications" => "error.label.specifications",
        "code" => "error.label.code",
        "reference" => "error.label.reference",
        "quantity" => "error.label.quantity",
        "minStock" => "error.label.minStock",
        "unitCost" => "error.label.unitCost",
        "counted" => "error.label.counted",
        // A field without a label of its own yet.
        _ => "error.label.item",
    })
}
