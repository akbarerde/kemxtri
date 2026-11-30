use std::{net::SocketAddr, process::ExitCode, time::Duration};

use axum::{BoxError, Json, Router, extract::State, http::StatusCode, routing::get};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_pg::{Pool, SYSTEM_MIGRATIONS, error::CommandError, migrate, run};
use kemxtri_server::{auth, config::Config, events::Events, portal, price, rpc};
use serde_json::json;
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

#[tokio::main]
async fn main() -> ExitCode {
    if let Err(error) = start().await {
        eprintln!("KEMXTRI: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn start() -> Result<(), BoxError> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let config = Config::from_env()?;
    if let [command, label] = args.as_slice()
        && command == "device-token"
    {
        portal::initialize(&config.data_dir)?;
        println!("{}", portal::create_device(&config.data_dir, label)?);
        return Ok(());
    }
    let owner = match args.as_slice() {
        [] => None,
        [command,email_flag,email,name_flag,name] if command=="create-owner" && email_flag=="--email" && name_flag=="--name" => Some((email,name)),
        _=>return Err("Usage: kemxtri-server [create-owner --email <email> --name <name> | device-token <label>]".into()),
    };
    let database_url = config.database_url.clone();
    let pool = tokio::task::spawn_blocking(move || {
        let pool = Pool::connect_with_retry(&database_url)?;
        for entry in migrate(&pool, &[SYSTEM_MIGRATIONS, auth::MIGRATIONS])? {
            println!("Applied migration {} v{}", entry.module, entry.version);
        }
        Ok::<_, kemxtri_pg::DbError>(pool)
    })
    .await??;

    let result = serve(pool.clone(), config, owner).await;
    close(pool).await?;
    result
}

async fn serve(
    pool: Pool,
    config: Config,
    owner: Option<(&String, &String)>,
) -> Result<(), BoxError> {
    if let Some((email, name)) = owner {
        let password = auth::create_owner(&pool, email, name).await?;
        println!("Owner created for {email}\nPassword: {password}");
        return Ok(());
    }

    let data = config.data_dir.clone();
    tokio::task::spawn_blocking(move || portal::initialize(&data)).await??;
    let events = Events::default();
    let web = ServeDir::new(&config.frontend_dir)
        .fallback(ServeFile::new(config.frontend_dir.join("index.html")));
    let api = Router::new()
        .route("/api/health", get(api_health))
        .with_state(pool.clone())
        .merge(rpc::router(
            pool.clone(),
            config.public_origin.parse()?,
            events.clone(),
        ))
        .merge(auth::router(pool.clone(), &config))
        .merge(portal::router(pool.clone(), &config))
        .route(
            "/api/{*unknown}",
            axum::routing::any(|| async { StatusCode::NOT_FOUND }),
        );
    let app = Router::new()
        .route("/health", get(health))
        .with_state(pool.clone())
        .merge(api)
        .merge(price::router())
        .fallback_service(web);
    let listener = TcpListener::bind((config.host, config.port)).await?;
    let purge = tokio::spawn(purge_expired(pool));
    println!("KEMXTRI listening on {}", listener.local_addr()?);
    let served = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        events.close();
    })
    .await;
    purge.abort();
    let _ = purge.await;
    served?;
    Ok(())
}

// Dropping the last pool handle closes blocking connections, so it must not
// happen on an async worker thread.
async fn close(pool: Pool) -> Result<(), BoxError> {
    tokio::task::spawn_blocking(move || drop(pool)).await?;
    Ok(())
}

type HealthError = (StatusCode, Json<CommandError>);

async fn health(State(pool): State<Pool>) -> Result<&'static str, HealthError> {
    run(&pool, |tx| {
        tx.query_one("SELECT 1", &[])?;
        Ok("ok")
    })
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, Json(error)))
}

async fn api_health(state: State<Pool>) -> Result<Json<serde_json::Value>, HealthError> {
    health(state).await?;
    Ok(Json(json!({"ok":true})))
}

async fn purge_expired(pool: Pool) {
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
            tx.batch(
                "DELETE FROM accounts.sessions WHERE expires_at <= now();
                      DELETE FROM accounts.links WHERE expires_at <= now();
                      DELETE FROM accounts.attempts WHERE until <= now();",
            )?;
            Ok(())
        })
        .await;
    }
}
