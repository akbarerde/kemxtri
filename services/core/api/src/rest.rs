use std::collections::BTreeMap;

use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Request, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
};
use kemxtri_inventory::{ItemDto, ItemInput};
use kemxtri_kernel::message::{Message, Param};
use kemxtri_organizer_core::price::{PriceItem, Quote, price_order};
use kemxtri_postgres::{Pool, error::CommandError, run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::timeout;
use tower_http::cors::CorsLayer;
use utoipa::{OpenApi, ToSchema, openapi};
use uuid::Uuid;

use crate::{
    config::Config,
    events::Events,
    organizer::{latest_prices, quote_items_valid},
    rpc::{RPC_TIMEOUT, Reply, Rpc, status_for},
};

const REQUEST_ID: &str = "x-request-id";
const WRISTBAND_QUOTES: &str = "/catalog/wristband-quotes";
const INVENTORY_ITEMS: &str = "/admin/inventory/items";

#[derive(OpenApi)]
#[openapi(
    info(
        title = "KEMXTRI Core API", version = "1.0.0", license(name = "UNLICENSED"),
        description = "Responses from resource handlers carry a server-generated X-Request-ID. Problem Details repeat the same identifier in request_id."
    ),
    paths(quote, add_inventory_item),
    modifiers(&BearerSecurity),
    servers(
        (url = "/v1", description = "Core API"),
        (url = "/api/v1", description = "Same-origin web proxy")
    )
)]
struct Contract;

struct BearerSecurity;

impl utoipa::Modify for BearerSecurity {
    fn modify(&self, document: &mut openapi::OpenApi) {
        use openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
        if let Some(components) = &mut document.components {
            components.add_security_scheme(
                "bearer",
                SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
            );
        }
    }
}

pub fn openapi() -> openapi::OpenApi {
    Contract::openapi()
}

#[derive(Clone)]
struct Resources {
    pool: Pool,
    rpc: Rpc,
}

pub fn router(pool: Pool, config: &Config, events: Events) -> Router {
    let origins = [
        &config.sites.organizer.origin,
        &config.sites.marketplace.origin,
    ]
    .map(|origin| {
        origin
            .parse::<HeaderValue>()
            .expect("validated site origin")
    });
    let resources = Router::new()
        .route(WRISTBAND_QUOTES, post(quote))
        .route(INVENTORY_ITEMS, post(add_inventory_item))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn(request_context))
        .layer(
            CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([Method::POST])
                .allow_headers([
                    header::CONTENT_TYPE,
                    header::AUTHORIZATION,
                    header::HeaderName::from_static("idempotency-key"),
                    header::HeaderName::from_static("x-device-id"),
                ])
                .expose_headers([header::HeaderName::from_static(REQUEST_ID)]),
        )
        .with_state(Resources {
            rpc: Rpc::new(pool.clone(), events),
            pool,
        });

    Router::new()
        .nest("/v1", resources.clone())
        .nest("/api/v1", resources)
}

#[derive(Clone)]
struct RequestId(String);

async fn request_context(mut request: Request, next: Next) -> Response {
    let id = RequestId(Uuid::now_v7().to_string());
    request.extensions_mut().insert(id.clone());
    let mut response = next.run(request).await;
    response.headers_mut().insert(
        REQUEST_ID,
        id.0.parse().expect("UUID is a valid header value"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[derive(Serialize, ToSchema)]
struct Problem {
    #[serde(rename = "type")]
    problem_type: &'static str,
    title: &'static str,
    status: u16,
    code: String,
    detail: &'static str,
    request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    params: BTreeMap<String, ProblemParam>,
}

#[derive(Serialize, ToSchema)]
#[serde(untagged)]
enum ProblemParam {
    Text(String),
    Number(f64),
    Localized(ProblemMessage),
}

#[derive(Serialize, ToSchema)]
struct ProblemMessage {
    key: String,
    #[schema(no_recursion)]
    params: BTreeMap<String, ProblemParam>,
}

impl Problem {
    fn new(status: StatusCode, code: &str, detail: &'static str, id: &RequestId) -> Self {
        Self {
            problem_type: "about:blank",
            title: status.canonical_reason().unwrap_or("Request failed"),
            status: status.as_u16(),
            code: code.to_owned(),
            detail,
            request_id: id.0.clone(),
            field: None,
            params: BTreeMap::new(),
        }
    }

    fn invalid(id: &RequestId) -> Self {
        Self::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "error.organizer.invalidRequest",
            "Submit between 1 and 20 items with valid material names and quantities.",
            id,
        )
    }

    fn localized(mut self, message: Message) -> Self {
        self.code = message.key.to_owned();
        self.params = message
            .params
            .into_iter()
            .map(|(name, value)| {
                let value = match value {
                    Param::Text(text) => ProblemParam::Text(text),
                    Param::Number(number) => ProblemParam::Number(number),
                    Param::Message(nested) => ProblemParam::Text(nested.to_string()),
                };
                (name.to_owned(), value)
            })
            .collect();
        self
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        (
            StatusCode::from_u16(self.status).expect("problem status comes from StatusCode"),
            [(header::CONTENT_TYPE, "application/problem+json")],
            Json(self),
        )
            .into_response()
    }
}

#[derive(Deserialize, ToSchema)]
#[schema(min_items = 1, max_items = 20)]
struct QuoteRequest(Vec<PriceItem>);

#[utoipa::path(
    post, path = "/catalog/wristband-quotes", operation_id = "quoteWristbands",
    request_body(content = inline(QuoteRequest), description = "Between 1 and 20 items"),
    responses(
        (status = 200, description = "Estimate using the latest published price table", body = Quote,
            headers(("X-Request-ID" = String, description = "Server request identifier"))),
        (status = 404, description = "Prices have not been published", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Request body exceeds 1 MiB", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "Expected JSON", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid items or quote rejected", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Pricing unavailable", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn quote(
    State(Resources { pool, .. }): State<Resources>,
    Extension(id): Extension<RequestId>,
    input: Result<Json<QuoteRequest>, JsonRejection>,
) -> Response {
    let items = match input {
        Ok(Json(QuoteRequest(items))) if quote_items_valid(&items) => items,
        Err(error)
            if matches!(
                error.status(),
                StatusCode::PAYLOAD_TOO_LARGE | StatusCode::UNSUPPORTED_MEDIA_TYPE
            ) =>
        {
            return Problem::new(
                error.status(),
                "error.organizer.invalidRequest",
                "Submit a JSON body of at most 1 MiB.",
                &id,
            )
            .into_response();
        }
        _ => return Problem::invalid(&id).into_response(),
    };
    let table = match run(&pool, latest_prices).await {
        Ok(Some(table)) => table,
        Ok(None) => {
            return Problem::new(
                StatusCode::NOT_FOUND,
                "products.empty",
                "No wristband prices are published yet.",
                &id,
            )
            .into_response();
        }
        Err(error) => {
            eprintln!("Core quote failed ({}): {error}", id.0);
            return Problem::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "error.organizer.engineUnavailable",
                "Pricing is temporarily unavailable.",
                &id,
            )
            .into_response();
        }
    };
    match price_order(&table, &items, 0) {
        Ok(quote) => Json(quote).into_response(),
        Err(error) => Problem::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "error.organizer.invalidRequest",
            "The requested items cannot be quoted using the current price table.",
            &id,
        )
        .localized(error.message())
        .into_response(),
    }
}

#[utoipa::path(
    post, path = "/admin/inventory/items", operation_id = "createInventoryItem",
    security(("bearer" = [])),
    params(("Idempotency-Key" = String, Header, min_length = 1, max_length = 100,
        description = "Reuse the same key only for an identical operation")),
    request_body = ItemInput,
    responses(
        (status = 201, description = "Inventory item created", body = ItemDto,
            headers(("X-Request-ID" = String, description = "Server request identifier"))),
        (status = 401, description = "Active bearer session required", body = Problem, content_type = "application/problem+json"),
        (status = 403, description = "Internal account required", body = Problem, content_type = "application/problem+json"),
        (status = 404, description = "Required record was not found", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Item or operation conflicts with existing data", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "Request body exceeds 1 MiB", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "Expected JSON", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "Invalid item or idempotency key", body = Problem, content_type = "application/problem+json"),
        (status = 500, description = "Inventory could not complete the operation", body = Problem, content_type = "application/problem+json"),
        (status = 504, description = "Outcome is unknown; retry with the same key", body = Problem, content_type = "application/problem+json"),
    )
)]
async fn add_inventory_item(
    State(Resources { rpc, .. }): State<Resources>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    input: Result<Json<ItemInput>, JsonRejection>,
) -> Response {
    if let Err(error) = &input
        && matches!(
            error.status(),
            StatusCode::PAYLOAD_TOO_LARGE | StatusCode::UNSUPPORTED_MEDIA_TYPE
        )
    {
        return Problem::new(
            error.status(),
            "error.rpc.invalidArguments",
            "Submit a JSON body of at most 1 MiB.",
            &id,
        )
        .into_response();
    }
    let input = input
        .map(|Json(input)| input)
        .map_err(|_| CommandError::validation("args", Message::new("error.rpc.invalidArguments")));
    let response_id = id.clone();
    timeout(
        RPC_TIMEOUT,
        rpc.create_inventory_item(headers, input, move |result| match result {
            Ok(reply) => inventory_response(reply, &response_id),
            Err(error) => inventory_problem(status_for(&error), json!(error), &response_id),
        }),
    )
    .await
    .unwrap_or_else(|_| {
        Problem::new(
            StatusCode::GATEWAY_TIMEOUT,
            "error.rpc.timeout",
            "The outcome is unknown. Retry with the same idempotency key.",
            &id,
        )
        .into_response()
    })
}

fn inventory_response(reply: Reply, id: &RequestId) -> Response {
    if reply.status.is_success() {
        return (StatusCode::CREATED, Json(reply.body)).into_response();
    }
    inventory_problem(reply.status, reply.body, id)
}

fn inventory_problem(status: StatusCode, body: Value, id: &RequestId) -> Response {
    if status.is_server_error() {
        return Problem::new(
            status,
            "error.database",
            "Inventory could not complete the operation.",
            id,
        )
        .into_response();
    }
    let text = &body["text"];
    let detail = match status {
        StatusCode::UNAUTHORIZED => "Sign in to continue.",
        StatusCode::FORBIDDEN => "Your account cannot perform this action.",
        StatusCode::CONFLICT => "The operation conflicts with existing data.",
        _ => "Check the item details and try again.",
    };
    let mut problem = Problem::new(
        status,
        text["key"].as_str().unwrap_or("error.rpc.invalidArguments"),
        detail,
        id,
    );
    problem.field = body["field"].as_str().map(str::to_owned);
    problem.params = inventory_params(&text["params"]);
    problem.into_response()
}

fn inventory_params(value: &Value) -> BTreeMap<String, ProblemParam> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(key, value)| {
            let param = if let Some(text) = value["text"].as_str() {
                ProblemParam::Text(text.to_owned())
            } else if let Some(number) = value["number"].as_f64() {
                ProblemParam::Number(number)
            } else {
                let message = value.get("message")?;
                ProblemParam::Localized(ProblemMessage {
                    key: message["key"].as_str()?.to_owned(),
                    params: inventory_params(&message["params"]),
                })
            };
            Some((key.to_owned(), param))
        })
        .collect()
}
