//! Data shapes that cross the IPC boundary.
//!
//! No `i64`/`u64` here: specta exports those as `bigint`. Timestamps are
//! Unix milliseconds as `f64`, ids are lowercase hyphenated UUID strings.

use serde::{Deserialize, Serialize};
use specta::Type;

/// Editable fields of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ItemInput {
    pub name: String,
    pub category: String,
}

/// One item in the warehouse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
    pub id: String,
    pub name: String,
    pub category: String,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
}
