mod error;
mod price;

use std::{env, net::IpAddr, time::Duration};

use axum::{
    BoxError, Json, Router,
    error_handling::HandleErrorLayer,
    extract::DefaultBodyLimit,
    response::IntoResponse,
    routing::{get, post},
};
use serde_json::json;
use tokio::net::TcpListener;
use tower::{ServiceBuilder, timeout::TimeoutLayer};

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    let host: IpAddr = env::var("ENGINE_HOST")
        .unwrap_or_else(|_| "127.0.0.1".into())
        .parse()?;
    let port = env::var("ENGINE_PORT")
        .unwrap_or_else(|_| "3101".into())
        .parse()?;
    let app = Router::new()
        .route("/health", get(|| async { Json(json!({ "ok": true })) }))
        .route("/price/check", post(price::check))
        .route("/price", post(price::quote))
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(
            ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|_: BoxError| async {
                    error::ApiError::timeout().into_response()
                }))
                .layer(TimeoutLayer::new(Duration::from_secs(10))),
        );
    let listener = TcpListener::bind((host, port)).await?;
    println!(
        "KEMXTRI portal engine listening on {}",
        listener.local_addr()?
    );
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
