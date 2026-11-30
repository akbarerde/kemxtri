//! App inputs and snapshots, with quantities in units and money in Rupiah.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PurchaseKind {
    Order,
    Receipt,
    Bill,
    Payment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PurchaseStatus {
    Draft,
    Sent,
    Closed,
    Cancelled,
    Received,
    Posted,
    Recorded,
    Void,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum BillPaymentStatus {
    Unpaid,
    PartlyPaid,
    Paid,
    Overdue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PurchasePaymentMethod {
    Cash,
    Transfer,
    Other,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SupplierSnapshot {
    pub id: String,
    pub code: String,
    pub name: String,
    pub address: String,
    pub city: String,
    pub tax_id: String,
    pub payment_terms_days: u32,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseItemSnapshot {
    pub id: String,
    pub code: String,
    pub name: String,
    pub uom: String,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderInput {
    pub supplier_id: String,
    pub date: String,
    pub expected_date: Option<String>,
    pub notes: String,
    /// None means PPN is off, Some(0) is a zero rate.
    pub tax_rate_bp: Option<u32>,
    pub lines: Vec<PurchaseOrderLineInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderLineInput {
    pub item_id: String,
    pub description: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub discount_bp: u32,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseQuantityInput {
    pub order_line_id: String,
    pub quantity: f64,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GoodsReceiptInput {
    pub date: String,
    pub notes: String,
    pub lines: Vec<PurchaseQuantityInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseBillInput {
    pub date: String,
    pub due_date: Option<String>,
    pub invoice_number: String,
    pub notes: String,
    pub lines: Vec<PurchaseQuantityInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMadeInput {
    pub date: String,
    pub amount: f64,
    pub method: PurchasePaymentMethod,
    pub reference: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseSummaryDto {
    pub kind: PurchaseKind,
    pub id: String,
    pub number: String,
    pub status: PurchaseStatus,
    pub date: String,
    pub supplier: SupplierSnapshot,
    pub total: Option<f64>,
    pub payment_status: Option<BillPaymentStatus>,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseAmountsDto {
    pub subtotal: f64,
    pub tax_rate_bp: Option<u32>,
    pub tax: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderDto {
    pub summary: PurchaseSummaryDto,
    pub notes: String,
    pub expected_date: Option<String>,
    pub amounts: PurchaseAmountsDto,
    pub lines: Vec<PurchaseOrderLineDto>,
    pub version: f64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseOrderLineDto {
    pub id: String,
    pub item: PurchaseItemSnapshot,
    pub description: String,
    pub quantity: f64,
    pub unit_price: f64,
    pub discount_bp: u32,
    pub amount: f64,
    pub received: f64,
    pub billed: f64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseQuantityDto {
    pub order_line_id: String,
    pub item: PurchaseItemSnapshot,
    pub description: String,
    pub quantity: f64,
    pub available: f64,
    pub unit_price: f64,
    pub discount_bp: u32,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GoodsReceiptDto {
    pub summary: PurchaseSummaryDto,
    pub order_id: String,
    pub notes: String,
    pub lines: Vec<PurchaseQuantityDto>,
    pub version: f64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PurchaseBillDto {
    pub summary: PurchaseSummaryDto,
    pub order_id: String,
    pub due_date: String,
    pub invoice_number: String,
    pub notes: String,
    pub amounts: PurchaseAmountsDto,
    pub paid: f64,
    pub outstanding: f64,
    pub lines: Vec<PurchaseQuantityDto>,
    pub version: f64,
}

#[derive(Debug, Clone, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PaymentMadeDto {
    pub summary: PurchaseSummaryDto,
    pub bill_id: String,
    pub method: PurchasePaymentMethod,
    pub reference: String,
    pub notes: String,
    pub version: f64,
}

/// Rust-only output. The composition root applies these to the warehouse.
pub struct ReceiptStockMove {
    pub item_id: String,
    pub uom: String,
    pub quantity: f64,
    pub unit_cost_sen: i64,
    pub value_sen: i64,
}

pub struct ReceiptStockMoves {
    pub reference: String,
    pub lines: Vec<ReceiptStockMove>,
}
