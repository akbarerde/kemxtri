use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use kemxtri_kernel::message::{Message, Param};
use kemxtri_organizer_core::price::PriceError;
use serde_json::{Map, Value, json};

pub(crate) struct ApiError(StatusCode, Message);

impl From<PriceError> for ApiError {
    fn from(error: PriceError) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, error.message())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let Self(status, message) = self;
        let params: Map<String, Value> = message
            .params
            .into_iter()
            .map(|(name, value)| {
                let value = match value {
                    Param::Text(text) => json!(text),
                    Param::Number(number) => json!(number),
                    Param::Message(nested) => json!(nested.to_string()),
                };
                (name.to_owned(), value)
            })
            .collect();
        (
            status,
            Json(json!({ "key": message.key, "params": params })),
        )
            .into_response()
    }
}
