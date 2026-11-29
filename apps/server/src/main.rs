mod error;
mod price;

use std::time::Duration;

use axum::{
    BoxError, Router,
    error_handling::HandleErrorLayer,
    extract::DefaultBodyLimit,
    response::IntoResponse,
    routing::{get, post},
};
use kemxtri_server::config::Config;
use tokio::net::TcpListener;
use tower::{ServiceBuilder, timeout::TimeoutLayer};

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    let config = Config::from_env()?;
    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/price/check", post(price::check))
        .route("/price", post(price::quote))
        .route("/price/quote", post(price::quote))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(
            ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|_: BoxError| async {
                    error::ApiError::timeout().into_response()
                }))
                .layer(TimeoutLayer::new(Duration::from_secs(10))),
        );
    let listener = TcpListener::bind((config.host, config.port)).await?;
    println!("KEMXTRI server listening on {}", listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
