use axum::{
    Json,
    extract::rejection::JsonRejection,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use kemxtri_kernel::message::{Message, Param};
use kemxtri_organizer_core::price::PriceError;
use serde_json::{Map, Value, json};

pub(crate) struct ApiError(StatusCode, Message);

impl ApiError {
    pub(crate) fn timeout() -> Self {
        Self(
            StatusCode::REQUEST_TIMEOUT,
            Message::new("error.organizer.requestTimeout"),
        )
    }
}

impl From<PriceError> for ApiError {
    fn from(error: PriceError) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, error.message())
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            return Self(
                StatusCode::PAYLOAD_TOO_LARGE,
                PriceError::TooLarge.message(),
            );
        }
        Self(
            StatusCode::UNPROCESSABLE_ENTITY,
            Message::new("error.organizer.invalidRequest"),
        )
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
