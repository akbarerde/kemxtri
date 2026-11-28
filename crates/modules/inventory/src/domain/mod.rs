//! Inventory items and their rules.

use kemxtri_kernel::define_id;

define_id!(ItemId);

/// The category whose items are wristband materials.
pub const MATERIAL_CATEGORY: &str = "Material";

pub(crate) const STOCK_NOTE_MAX: usize = 160;

/// A value that breaks an item rule. `field` names the offending input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DomainError {
    /// The text is empty after trimming.
    Empty { field: &'static str },
    /// The text has more than `max` characters.
    TooLong { field: &'static str, max: usize },
}

pub(crate) fn bounded_text(
    raw: &str,
    field: &'static str,
    max: usize,
) -> Result<String, DomainError> {
    let value = raw.trim();
    if value.is_empty() {
        return Err(DomainError::Empty { field });
    }
    if value.chars().count() > max {
        return Err(DomainError::TooLong { field, max });
    }
    Ok(value.to_owned())
}

/// An item's name: 1 to 40 characters, as long as a wristband's material.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemName(String);

impl ItemName {
    pub(crate) const MAX: usize = 40;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "name", Self::MAX).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The name compared without case.
    pub(crate) fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// An item's category: 1 to 40 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemCategory(String);

impl ItemCategory {
    pub(crate) const MAX: usize = 40;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "category", Self::MAX).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The category compared without case.
    pub(crate) fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// One item in the warehouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) specifications: String,
    pub(crate) uom: String,
    pub(crate) id: ItemId,
    pub(crate) name: ItemName,
    pub(crate) category: ItemCategory,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
    pub(crate) stock_on_hand: u32,
}

pub(crate) struct StockMovement {
    pub(crate) id: i64,
    pub(crate) item_name: String,
    pub(crate) item_category: String,
    pub(crate) delta: i64,
    pub(crate) balance_after: u32,
    pub(crate) note: String,
    pub(crate) recorded_at_ms: i64,
}
