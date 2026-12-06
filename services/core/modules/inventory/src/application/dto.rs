//! Data shapes that cross the IPC boundary.
//!
//! No `i64`/`u64` here: specta exports those as `bigint`. Quantities are in
//! units and money in Rupiah, both as `f64` (stored as thousandths and sen);
//! timestamps are Unix milliseconds as `f64`, and ids are strings.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Category details displayed in Inventory and supplied when creating one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
pub struct CategoryDto {
    pub name: String,
    pub description: String,
    pub parent: Option<String>,
    /// Ignored when saving: send `expected_version` to `update_category`.
    #[serde(default, deserialize_with = "null_as_zero")]
    #[specta(type = Option<f64>)]
    pub version: f64,
}

/// Accepts a missing or `null` version (the generated client type allows both).
fn null_as_zero<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(0.0))
}

/// Editable fields of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ItemInput {
    pub code: String,
    pub specifications: String,
    pub uom: String,
    pub name: String,
    pub category: String,
    pub min_stock: f64,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

/// One item in the warehouse, with its stock and value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
    pub specifications: String,
    pub uom: String,
    pub id: String,
    pub code: String,
    pub name: String,
    pub category: String,
    pub min_stock: f64,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
    pub on_hand: f64,
    /// Sheets wristbands still to print have reserved.
    pub reserved: f64,
    /// On hand − reserved; negative when reservations exceed the stock.
    pub available: f64,
    /// Moving-average cost per unit, in Rupiah.
    pub avg_cost: f64,
    pub stock_value: f64,
    pub version: f64,
}

/// A manual movement's direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StockDirection {
    In,
    Out,
}

/// What a recorded movement was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MovementKindDto {
    In,
    Out,
    Opname,
    Production,
}

/// A manual Stock in or Stock out. `unit_cost` (Rupiah) is used for Stock
/// in only; `reference` and `note` may be empty.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StockMovementInput {
    pub direction: StockDirection,
    pub quantity: f64,
    pub unit_cost: f64,
    pub reference: String,
    pub note: String,
}

/// A recorded movement, with the item details as they were at the time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StockMovementDto {
    /// Stable movement sequence, encoded as a string.
    pub id: String,
    pub item_code: String,
    pub item_name: String,
    pub item_category: String,
    pub kind: MovementKindDto,
    /// Signed: negative for stock that left.
    pub quantity: f64,
    pub balance_after: f64,
    pub unit_cost: f64,
    /// Signed, like `quantity`.
    pub value: f64,
    pub reference: String,
    pub note: String,
    pub recorded_at_ms: f64,
}

/// A sheet material's stock as a wristband sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MaterialStockDto {
    pub item_name: String,
    pub on_hand: f64,
    /// On hand − every other wristband's reservation.
    pub available: f64,
}

/// Whether a Stock Opname can still change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum OpnameStatus {
    Draft,
    Posted,
}

/// A Stock Opname in the list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpnameSummaryDto {
    pub id: String,
    /// `OPN-YYYY-NNNN`.
    pub number: String,
    pub status: OpnameStatus,
    pub note: String,
    pub created_at_ms: f64,
    pub posted_at_ms: Option<f64>,
    pub counted_items: u32,
    /// Value of the differences posted (Rupiah, signed); 0 while a draft.
    pub difference_value: f64,
    pub version: f64,
}

/// One item of a Stock Opname. A draft lists every item (`counted` is
/// `None` when not counted yet) with its live stock; a posted opname lists
/// the counted items as they were.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpnameLineDto {
    pub item_id: String,
    pub item_code: String,
    pub item_name: String,
    pub item_category: String,
    pub uom: String,
    /// The system quantity: live while a draft, as posted afterwards.
    pub on_hand: f64,
    pub counted: Option<f64>,
    /// counted − on hand.
    pub difference: Option<f64>,
}

/// A Stock Opname with its lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpnameDto {
    pub id: String,
    pub number: String,
    pub status: OpnameStatus,
    pub note: String,
    pub created_at_ms: f64,
    pub posted_at_ms: Option<f64>,
    pub lines: Vec<OpnameLineDto>,
    pub version: f64,
}

/// A counted item of a draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpnameLineInput {
    pub item_id: String,
    pub counted: f64,
}

/// A draft's note and counted items (items left out are not counted).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpnameInput {
    pub note: String,
    pub lines: Vec<OpnameLineInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}
