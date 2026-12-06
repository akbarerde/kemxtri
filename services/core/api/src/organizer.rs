//! The organizer dashboard's API: profiles, published prices and quotes, on
//! PostgreSQL through the `kemxtri-organizer` module.

pub mod documents;
mod onboarding;
mod web;
pub(crate) use web::{latest_prices, quote_items_valid};

use crate::config::Config;
use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{HeaderValue, StatusCode, header},
    response::Response,
    routing::{any, get, post},
};
use kemxtri_postgres::Pool;
use serde_json::json;
use std::sync::Arc;

type Error = (StatusCode, Json<serde_json::Value>);
type Reply = Result<Response, Error>;

#[derive(Clone)]
struct Organizer {
    pool: Pool,
    site: Arc<crate::config::Site>,
}

pub fn router(pool: Pool, config: &Config) -> Router {
    let state = Organizer {
        pool,
        site: Arc::new(config.sites.organizer.clone()),
    };
    Router::new()
        // Console builds from before hub stage 5 still sync with these paths.
        .route("/api/console/{*path}", any(update_console))
        .route("/api/organizer/prices", get(web::prices))
        .route("/api/organizer/quote", post(web::quote))
        .route("/api/organizer/contact", get(web::contact))
        .route(
            "/api/organizer/profile",
            get(web::profile).post(web::save_profile),
        )
        .route(
            "/api/organizer/language",
            get(web::language).post(web::set_language),
        )
        .route(
            "/api/v1/organizers",
            get(onboarding::list).post(onboarding::start),
        )
        .route(
            "/v1/organizers",
            get(onboarding::list).post(onboarding::start),
        )
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                response
            },
        ))
        .with_state(state)
}

fn internal(err: impl std::fmt::Display) -> Error {
    eprintln!("Organizer operation failed: {err}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"error":"database"})),
    )
}

fn invalid() -> Error {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({"key":"error.organizer.invalidRequest","params":{}})),
    )
}

/// Old Console builds still call the device-token sync; the server no longer
/// has it, and Console now publishes prices over RPC.
async fn update_console() -> Error {
    (
        StatusCode::GONE,
        Json(json!({"key":"error.organizer.updateConsole","params":{}})),
    )
}
