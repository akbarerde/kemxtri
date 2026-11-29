use axum::{Json, extract::rejection::JsonRejection, http::StatusCode};
use kemxtri_portal_core::price::{PriceItem, PriceTable, Quote, check_table, price_order};
use serde::Deserialize;

use crate::error::ApiError;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PriceRequest {
    table: PriceTable,
    items: Vec<PriceItem>,
    shipping_rp: i64,
}

pub(crate) async fn check(
    body: Result<Json<PriceTable>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    check_table(&body?.0)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn quote(
    body: Result<Json<PriceRequest>, JsonRejection>,
) -> Result<Json<Quote>, ApiError> {
    let Json(request) = body?;
    Ok(Json(price_order(
        &request.table,
        &request.items,
        request.shipping_rp,
    )?))
}
