mod error;
mod price;

use std::{process::ExitCode, time::Duration};

use axum::{
    BoxError, Json, Router,
    error_handling::HandleErrorLayer,
    extract::{DefaultBodyLimit, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_pg::{Pool, SYSTEM_MIGRATIONS, error::CommandError, migrate, run};
use kemxtri_server::{config::Config, events::Events, rpc};
use tokio::net::TcpListener;
use tower::{ServiceBuilder, timeout::TimeoutLayer};

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(error) = serve().await {
        eprintln!("KEMXTRI server: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn serve() -> Result<(), BoxError> {
    let config = Config::from_env()?;
    let pool = tokio::task::spawn_blocking(move || {
        let pool = Pool::connect_with_retry(&config.database_url)?;
        for entry in migrate(&pool, &[SYSTEM_MIGRATIONS])? {
            println!("Applied migration {} v{}", entry.module, entry.version);
        }
        Ok::<_, kemxtri_pg::DbError>(pool)
    })
    .await??;

    let pricing = Router::new()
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
    let events = Events::default();
    let app = Router::new()
        .route("/health", get(health))
        .with_state(pool.clone())
        .merge(rpc::router(
            pool.clone(),
            config.public_origin.trim_end_matches('/').parse()?,
            config.auth_secret,
            events.clone(),
        ))
        .merge(pricing);
    let listener = TcpListener::bind((config.host, config.port)).await?;
    tokio::spawn(purge_idempotency(pool));
    println!("KEMXTRI server listening on {}", listener.local_addr()?);
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            events.close();
        })
        .await?;
    Ok(())
}

async fn health(
    State(pool): State<Pool>,
) -> Result<&'static str, (StatusCode, Json<CommandError>)> {
    run(&pool, |tx| {
        tx.query_one("SELECT 1", &[])?;
        Ok("ok")
    })
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, Json(error)))
}

async fn purge_idempotency(pool: Pool) {
    const RETENTION_MS: i64 = 7 * 24 * 60 * 60 * 1000;
    let mut interval = tokio::time::interval(Duration::from_secs(3600));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        let _ = run(&pool, |tx| {
            let cutoff = SystemClock.now_unix_ms() - RETENTION_MS;
            tx.execute(
                "DELETE FROM system.idempotency WHERE created_at_ms < $1",
                &[&cutoff],
            )?;
            Ok(())
        })
        .await;
    }
}
