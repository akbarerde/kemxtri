use axum::{Json, extract::rejection::JsonRejection, http::StatusCode};
use kemxtri_organizer_core::price::{PriceItem, PriceTable, Quote, check_table, price_order};
use serde::Deserialize;

use crate::error::ApiError;

pub fn router() -> axum::Router {
    use axum::{
        BoxError, Router, error_handling::HandleErrorLayer, extract::DefaultBodyLimit,
        response::IntoResponse, routing::post,
    };
    use tower::{ServiceBuilder, timeout::TimeoutLayer};
    Router::new()
        .route("/price/check", post(check))
        .route("/price", post(quote))
        .route("/price/quote", post(quote))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(
            ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|_: BoxError| async {
                    ApiError::timeout().into_response()
                }))
                .layer(TimeoutLayer::new(std::time::Duration::from_secs(10))),
        )
}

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
