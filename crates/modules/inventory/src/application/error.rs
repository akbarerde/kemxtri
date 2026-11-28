//! Use-case errors.

use kemxtri_kernel::message::Message;

use crate::domain::DomainError;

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
    /// The wristband's material is not an item of the Material category,
    /// for example after an import from another PC.
    #[error(
        "“{name}” isn't a material in Inventory. Choose a material from Inventory for this wristband."
    )]
    UnknownMaterial { name: String },
    #[error("“{name}” is linked to a wristband and cannot be deleted.")]
    MaterialAllocated { name: String },
    #[error("Enter a whole number greater than zero.")]
    InvalidStockQuantity,
    #[error("Only {available} in stock.")]
    InsufficientStock { available: u32 },
    #[error("This movement exceeds the maximum stock for this item.")]
    StockOverflow,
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
            Self::UnknownMaterial { name } => named("error.inventory.unknownMaterial", name),
            Self::MaterialAllocated { name } => named("error.inventory.allocatedMaterial", name),
            Self::InvalidStockQuantity => Message::new("error.inventory.invalidStockQuantity"),
            Self::InsufficientStock { available } => {
                Message::new("error.inventory.insufficientStock").with("available", *available)
            }
            Self::StockOverflow => Message::new("error.inventory.stockOverflow"),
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
        };
        Self::Invalid { field, message }
    }
}

impl From<rusqlite::Error> for InventoryError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.to_string())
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
        // A field without a label of its own yet.
        _ => "error.label.item",
    })
}
