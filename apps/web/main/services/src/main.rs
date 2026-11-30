use std::{net::SocketAddr, process::ExitCode, time::Duration};

use std::sync::Arc;

use axum::{
    BoxError, Json, Router,
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Pool, SYSTEM_MIGRATIONS, error::CommandError, migrate, run};
use kemxtri_server::{
    auth, backups,
    config::{Config, Sites},
    events::Events,
    import, organizer, rpc, services,
};
use serde_json::json;
use tokio::net::TcpListener;
use tower::ServiceExt;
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
    let import = match args.as_slice() {
        [command, rest @ ..] if command == "import" => Some(import::Args::parse(rest)?),
        _ => None,
    };
    let verify = match args.as_slice() {
        [command, rest @ ..] if command == "verify" => Some(import::Args::parse(rest)?),
        _ => None,
    };
    let verify_files = matches!(args.as_slice(), [command] if command == "verify-files");
    let owner = match args.as_slice() {
        [] => None,
        [command, ..] if command == "import" || command == "verify" => None,
        [command] if command == "verify-files" => None,
        [command,email_flag,email,name_flag,name] if command=="create-owner" && email_flag=="--email" && name_flag=="--name" => Some((email,name)),
        _=>return Err("Usage: kemxtri-server [create-owner --email <email> --name <name> | import --sqlite <copy.db> [options] | verify --sqlite <copy.db> [options] | verify-files]".into()),
    };
    let database_url = config.database_url.clone();
    let pool =
        tokio::task::spawn_blocking(move || Pool::connect_with_retry(&database_url)).await??;
    if let Some(args) = &import
        && args.wipe
    {
        let wiped = import::wipe(&pool, &config.database_url, &config.files_dir, args).await;
        if let Err(error) = wiped {
            close(pool).await?;
            return Err(error.to_string().into());
        }
    }
    let pool = tokio::task::spawn_blocking(move || {
        let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
        modules.extend(services::migrations());
        for entry in migrate(&pool, &modules)? {
            println!("Applied migration {} v{}", entry.module, entry.version);
        }
        Ok::<_, kemxtri_postgres::DbError>(pool)
    })
    .await??;

    let result = match (import, verify) {
        (Some(args), _) => import::run_import(&pool, &config, args).await,
        (None, Some(args)) => import::run_verify(&pool, &config, args).await,
        (None, None) if verify_files => import::verify_files(&pool, &config).await,
        (None, None) => serve(pool.clone(), config, owner).await,
    };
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

    let events = Events::default();
    let web = Web::new(&config.sites);
    let api = Router::new()
        .route("/api/health", get(api_health))
        .with_state(pool.clone())
        .merge(
            Router::new()
                .route("/api/sites", get(sites))
                .with_state(Arc::new(config.sites.clone())),
        )
        .merge(rpc::router(
            pool.clone(),
            vec![
                config.sites.organizer.origin.parse()?,
                config.sites.marketplace.origin.parse()?,
            ],
            events.clone(),
        ))
        .merge(rpc::bundles_router(
            pool.clone(),
            events.clone(),
            &config.files_dir,
        ))
        .merge(backups::router(pool.clone()))
        .merge(auth::router(pool.clone(), &config))
        .merge(organizer::router(pool.clone(), &config))
        .route(
            "/api/{*unknown}",
            axum::routing::any(|| async { StatusCode::NOT_FOUND }),
        );
    let app = Router::new()
        .route("/health", get(health))
        .with_state(pool.clone())
        .merge(api)
        .merge(Router::new().fallback(frontend).with_state(web));
    let listener = TcpListener::bind((config.host, config.port)).await?;
    backups::configure(&config);
    let backup_job = backups::spawn_job(&config);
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
    backup_job.abort();
    let _ = backup_job.await;
    served?;
    Ok(())
}

// Dropping the last pool handle closes blocking connections, so it must not
// happen on an async worker thread.
async fn close(pool: Pool) -> Result<(), BoxError> {
    tokio::task::spawn_blocking(move || drop(pool)).await?;
    Ok(())
}

type Frontend = ServeDir<ServeFile>;

/// Serves each site's built frontend, chosen by the request's `Host`.
#[derive(Clone)]
struct Web {
    sites: Arc<Sites>,
    marketplace: Frontend,
    organizer: Frontend,
}

impl Web {
    fn new(sites: &Sites) -> Self {
        let directory = |dir: &std::path::Path| {
            ServeDir::new(dir).fallback(ServeFile::new(dir.join("index.html")))
        };
        Self {
            marketplace: directory(&sites.marketplace.dir),
            organizer: directory(&sites.organizer.dir),
            sites: Arc::new(sites.clone()),
        }
    }
}

async fn frontend(State(web): State<Web>, request: Request) -> Response {
    let Some(site) = web.sites.resolve(request.headers()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let service = if site.name == "organizer" {
        web.organizer
    } else {
        web.marketplace
    };
    match service.oneshot(request).await {
        Ok(response) => response.into_response(),
        Err(error) => match error {},
    }
}

async fn sites(State(sites): State<Arc<Sites>>) -> Json<serde_json::Value> {
    Json(json!({
        "marketplace": sites.marketplace.origin,
        "organizer": sites.organizer.origin,
    }))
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
