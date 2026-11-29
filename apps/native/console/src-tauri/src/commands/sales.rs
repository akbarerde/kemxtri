//! Tauri adapters for Sales and Company settings.

use kemxtri_kernel::clock::SystemClock;
use kemxtri_sales::{
    Sales, SalesChildDraftInput, SalesCompany, SalesDocumentDto, SalesDraftInput, SalesError,
    SalesKind, SalesOrderProgressDto, SalesPaymentInput, SalesSummaryDto,
};
use tauri::State;

use crate::{error::CommandError, state::AppState, workflows::sales as workflow};

fn with_sales<T>(
    state: &AppState,
    f: impl FnOnce(&Sales<'_>) -> Result<T, SalesError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    Ok(f(&Sales::new(&conn, &SystemClock))?)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_list_documents(
    state: State<'_, AppState>,
    kind: SalesKind,
    utc_offset_minutes: i32,
) -> Result<Vec<SalesSummaryDto>, CommandError> {
    workflow::list_documents(&state, kind, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_get_document(
    state: State<'_, AppState>,
    kind: SalesKind,
    id: String,
    utc_offset_minutes: i32,
) -> Result<SalesDocumentDto, CommandError> {
    workflow::get_document(&state, kind, &id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_create_draft(
    state: State<'_, AppState>,
    kind: SalesKind,
    customer_id: String,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    workflow::create_draft(&state, kind, &customer_id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_create_from(
    state: State<'_, AppState>,
    kind: SalesKind,
    source_id: String,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    workflow::create_from(&state, kind, &source_id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_save_quotation(
    state: State<'_, AppState>,
    id: String,
    customer_id: String,
    input: SalesDraftInput,
) -> Result<(), CommandError> {
    workflow::save_quotation(&state, &id, &customer_id, input)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_save_order(
    state: State<'_, AppState>,
    id: String,
    customer_id: String,
    project_id: Option<String>,
    input: SalesDraftInput,
) -> Result<(), CommandError> {
    workflow::save_order(&state, &id, &customer_id, project_id.as_deref(), input)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_save_delivery(
    state: State<'_, AppState>,
    id: String,
    input: SalesChildDraftInput,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.save_delivery(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_save_invoice(
    state: State<'_, AppState>,
    id: String,
    input: SalesChildDraftInput,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.save_invoice(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_delete_draft(
    state: State<'_, AppState>,
    kind: SalesKind,
    id: String,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.delete_draft(kind, &id))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_finalize(
    state: State<'_, AppState>,
    kind: SalesKind,
    id: String,
) -> Result<(), CommandError> {
    workflow::finalize(&state, kind, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_order_progress(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<SalesOrderProgressDto>, CommandError> {
    with_sales(&state, |sales| sales.order_progress(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_record_payment(
    state: State<'_, AppState>,
    invoice_id: String,
    input: SalesPaymentInput,
    account_id: String,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    workflow::record_payment(&state, &invoice_id, input, &account_id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_accept_quotation(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.accept_quotation(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_reject_quotation(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.reject_quotation(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_cancel_order(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.cancel_order(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_void_delivery(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.void_delivery(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn sales_void_invoice(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    workflow::void_invoice(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_void_payment(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    workflow::void_payment(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn sales_get_company(state: State<'_, AppState>) -> Result<SalesCompany, CommandError> {
    with_sales(&state, |sales| sales.get_company())
}

#[tauri::command]
#[specta::specta]
pub async fn sales_save_company(
    state: State<'_, AppState>,
    input: SalesCompany,
) -> Result<(), CommandError> {
    with_sales(&state, |sales| sales.save_company(input))
}
