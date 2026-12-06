//! Partner shapes that cross IPC. Timestamps are Unix milliseconds.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Serialize, Deserialize, Type, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum PartnerKind {
    Customer,
    Supplier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PartnerInput {
    pub code: String,
    pub name: String,
    pub contact_person: String,
    pub phone: String,
    pub email: String,
    pub address: String,
    pub city: String,
    pub tax_id: String,
    pub payment_terms_days: u32,
    pub notes: String,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PartnerDto {
    pub id: String,
    pub kind: PartnerKind,
    pub code: String,
    pub name: String,
    pub contact_person: String,
    pub phone: String,
    pub email: String,
    pub address: String,
    pub city: String,
    pub tax_id: String,
    pub payment_terms_days: u32,
    pub notes: String,
    pub active: bool,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
    pub version: f64,
}
