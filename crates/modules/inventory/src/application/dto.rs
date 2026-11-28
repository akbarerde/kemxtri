//! Data shapes that cross the IPC boundary.
//!
//! No `i64`/`u64` here: specta exports those as `bigint`. Timestamps are
//! Unix milliseconds as `f64`, and ids are strings.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Category details displayed in Inventory and supplied when creating one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct CategoryDto {
    pub name: String,
    pub description: String,
    pub parent: Option<String>,
}

/// Editable fields of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ItemInput {
    pub specifications: String,
    pub uom: String,
    pub name: String,
    pub category: String,
}

/// One item in the warehouse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
    pub specifications: String,
    pub uom: String,
    pub id: String,
    pub name: String,
    pub category: String,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
    pub stock_on_hand: u32,
}

/// Whether the movement adds or removes stock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StockDirection {
    In,
    Out,
}

/// A movement of whole units, with an optional note (empty if omitted).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StockMovementInput {
    pub direction: StockDirection,
    pub quantity: u32,
    pub note: String,
}

/// A recorded movement, with the item details as they were at the time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StockMovementDto {
    /// Stable movement sequence, encoded as a string.
    pub id: String,
    pub item_name: String,
    pub item_category: String,
    pub direction: StockDirection,
    pub quantity: u32,
    pub balance_after: u32,
    pub note: String,
    pub recorded_at_ms: f64,
}
