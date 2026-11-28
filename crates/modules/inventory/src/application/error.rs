//! Use-case errors.

use crate::domain::DomainError;

/// Why an inventory use case failed. Messages are readable as-is in the UI.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum InventoryError {
    /// An input field breaks a rule.
    #[error("{message}")]
    Invalid {
        field: &'static str,
        message: String,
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

impl From<DomainError> for InventoryError {
    fn from(error: DomainError) -> Self {
        let (field, message) = match error {
            DomainError::Empty { field } => (field, format!("{} is required", label(field))),
            DomainError::TooLong { field, max } => (
                field,
                format!("{} must be at most {max} characters", label(field)),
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

fn label(field: &str) -> &str {
    match field {
        "name" => "Name",
        "category" => "Category",
        "description" => "Description",
        "note" => "Note",
        "uom" => "UOM",
        "specifications" => "Specifications",
        other => other,
    }
}
