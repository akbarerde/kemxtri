//! Sales shapes crossing IPC. Amounts are in Rupiah and timestamps in Unix milliseconds.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SalesKind {
    Quotation,
    Order,
    Delivery,
    Invoice,
    Payment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SalesStatus {
    Draft,
    Sent,
    Accepted,
    Rejected,
    Confirmed,
    Closed,
    Cancelled,
    Delivered,
    Issued,
    Recorded,
    Void,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum InvoicePaymentStatus {
    Unpaid,
    PartlyPaid,
    Paid,
    Overdue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PaymentMethod {
    Cash,
    Transfer,
    Other,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CustomerSnapshot {
    pub id: String,
    pub code: String,
    pub name: String,
    pub address: String,
    pub city: String,
    pub tax_id: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct ProjectSnapshot {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct WristbandSnapshot {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesSummaryDto {
    pub id: String,
    pub kind: SalesKind,
    pub number: String,
    pub status: SalesStatus,
    pub date: String,
    pub customer: CustomerSnapshot,
    pub project: Option<ProjectSnapshot>,
    pub project_deleted: bool,
    pub total: f64,
    pub payment_status: Option<InvoicePaymentStatus>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesDocumentDto {
    pub summary: SalesSummaryDto,
    pub source_id: Option<String>,
    pub valid_until: Option<String>,
    pub due_date: Option<String>,
    pub tax_rate_bp: Option<u32>,
    pub notes: String,
    pub created_at_ms: f64,
    pub updated_at_ms: f64,
    pub subtotal: f64,
    pub tax: f64,
    pub paid: f64,
    pub outstanding: f64,
    pub version: f64,
    pub method: Option<PaymentMethod>,
    pub reference: String,
    pub lines: Vec<SalesLineDto>,
    pub progress: Vec<SalesOrderProgressDto>,
    pub related: Vec<SalesLinkDto>,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesLineDto {
    pub id: String,
    pub description: String,
    pub quantity: u32,
    pub price: f64,
    pub discount_bp: u32,
    pub amount: f64,
    pub wristband: Option<WristbandSnapshot>,
    pub wristband_deleted: bool,
    pub order_line_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SalesOrderProgressDto {
    pub line: SalesLineDto,
    pub delivered: u32,
    pub invoiced: u32,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SalesLinkDto {
    pub id: String,
    pub kind: SalesKind,
    pub number: String,
    pub status: SalesStatus,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesLineInput {
    pub description: String,
    pub quantity: u32,
    pub price: f64,
    pub discount_bp: u32,
    pub wristband_id: Option<String>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesDraftInput {
    pub date: String,
    pub valid_until: Option<String>,
    pub tax_rate_bp: Option<u32>,
    pub notes: String,
    pub lines: Vec<SalesLineInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesChildDraftInput {
    pub date: String,
    pub due_date: Option<String>,
    pub tax_rate_bp: Option<u32>,
    pub notes: String,
    pub lines: Vec<OrderQuantityInput>,
    /// The version the editor loaded; `None` skips the check.
    #[serde(default)]
    pub expected_version: Option<f64>,
}

#[derive(Debug, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OrderQuantityInput {
    pub order_line_id: String,
    pub quantity: u32,
}

#[derive(Debug, Deserialize, Type)]
pub struct SalesPaymentInput {
    pub date: String,
    pub amount: f64,
    pub method: PaymentMethod,
    pub reference: String,
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SalesCompany {
    pub name: String,
    pub address: String,
    pub phone: String,
    pub email: String,
    pub tax_id: String,
    pub bank_details: String,
    pub invoice_footer: String,
}
