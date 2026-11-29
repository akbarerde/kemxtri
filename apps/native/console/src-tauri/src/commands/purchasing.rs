//! Purchase orders, goods receipts, bills and payments made.

use kemxtri_kernel::clock::SystemClock;
use kemxtri_purchasing::{
    GoodsReceiptDto, GoodsReceiptInput, PaymentMadeDto, PaymentMadeInput, PurchaseBillDto,
    PurchaseBillInput, PurchaseKind, PurchaseOrderDto, PurchaseOrderInput, PurchaseSummaryDto,
    Purchasing, PurchasingError,
};
use tauri::State;

use crate::{error::CommandError, state::AppState, workflows::purchasing};

fn with_purchasing<T>(
    state: &AppState,
    work: impl FnOnce(&Purchasing<'_>) -> Result<T, PurchasingError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    Ok(work(&Purchasing::new(&conn, &SystemClock))?)
}

#[tauri::command]
#[specta::specta]
pub async fn list_purchasing_documents(
    state: State<'_, AppState>,
    kind: PurchaseKind,
    utc_offset_minutes: i32,
) -> Result<Vec<PurchaseSummaryDto>, CommandError> {
    with_purchasing(&state, |p| {
        p.list_documents(kind, &p.local_date(utc_offset_minutes)?)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn related_purchasing_documents(
    state: State<'_, AppState>,
    kind: PurchaseKind,
    id: String,
    utc_offset_minutes: i32,
) -> Result<Vec<PurchaseSummaryDto>, CommandError> {
    with_purchasing(&state, |p| {
        p.related_documents(kind, &id, &p.local_date(utc_offset_minutes)?)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn delete_purchasing_draft(
    state: State<'_, AppState>,
    kind: PurchaseKind,
    id: String,
) -> Result<(), CommandError> {
    with_purchasing(&state, |p| p.delete_draft(kind, &id))
}

#[tauri::command]
#[specta::specta]
pub async fn get_purchase_order(
    state: State<'_, AppState>,
    id: String,
) -> Result<PurchaseOrderDto, CommandError> {
    with_purchasing(&state, |p| p.get_order(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn create_purchase_order(
    state: State<'_, AppState>,
    input: PurchaseOrderInput,
    utc_offset_minutes: i32,
) -> Result<PurchaseOrderDto, CommandError> {
    purchasing::create_order(&state, input, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn save_purchase_order(
    state: State<'_, AppState>,
    id: String,
    input: PurchaseOrderInput,
) -> Result<(), CommandError> {
    purchasing::save_order(&state, &id, input)
}

#[tauri::command]
#[specta::specta]
pub async fn send_purchase_order(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    purchasing::send_order(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn cancel_purchase_order(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_purchasing(&state, |p| p.cancel_order(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn get_goods_receipt(
    state: State<'_, AppState>,
    id: String,
) -> Result<GoodsReceiptDto, CommandError> {
    with_purchasing(&state, |p| p.get_receipt(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn create_goods_receipt(
    state: State<'_, AppState>,
    order_id: String,
    utc_offset_minutes: i32,
) -> Result<GoodsReceiptDto, CommandError> {
    purchasing::receipt_from_order(&state, &order_id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn save_goods_receipt(
    state: State<'_, AppState>,
    id: String,
    input: GoodsReceiptInput,
) -> Result<(), CommandError> {
    with_purchasing(&state, |p| p.save_receipt(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn receive_goods_receipt(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    purchasing::receive(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn void_goods_receipt(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    purchasing::void_receipt(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn get_purchase_bill(
    state: State<'_, AppState>,
    id: String,
    utc_offset_minutes: i32,
) -> Result<PurchaseBillDto, CommandError> {
    with_purchasing(&state, |p| {
        p.get_bill(&id, &p.local_date(utc_offset_minutes)?)
    })
}

#[tauri::command]
#[specta::specta]
pub async fn create_purchase_bill(
    state: State<'_, AppState>,
    order_id: String,
    utc_offset_minutes: i32,
) -> Result<PurchaseBillDto, CommandError> {
    purchasing::bill_from_order(&state, &order_id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn save_purchase_bill(
    state: State<'_, AppState>,
    id: String,
    input: PurchaseBillInput,
) -> Result<(), CommandError> {
    with_purchasing(&state, |p| p.save_bill(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn post_purchase_bill(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    purchasing::post_bill(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn void_purchase_bill(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    purchasing::void_bill(&state, &id)
}

#[tauri::command]
#[specta::specta]
pub async fn get_payment_made(
    state: State<'_, AppState>,
    id: String,
) -> Result<PaymentMadeDto, CommandError> {
    with_purchasing(&state, |p| p.get_payment(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn record_payment_made(
    state: State<'_, AppState>,
    bill_id: String,
    input: PaymentMadeInput,
    account_id: String,
    utc_offset_minutes: i32,
) -> Result<PaymentMadeDto, CommandError> {
    purchasing::record_payment(&state, &bill_id, input, &account_id, utc_offset_minutes)
}

#[tauri::command]
#[specta::specta]
pub async fn void_payment_made(state: State<'_, AppState>, id: String) -> Result<(), CommandError> {
    purchasing::void_payment(&state, &id)
}
