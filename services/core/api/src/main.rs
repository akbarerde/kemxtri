use std::{net::SocketAddr, process::ExitCode, time::Instant};

use std::sync::Arc;

use axum::{
    BoxError, Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use kemxtri_api::{
    access, auth, backups,
    config::{Config, Sites},
    durable,
    events::Events,
    import, maintenance, notifications, organizer, rest, rpc, webhooks,
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Pool, error::CommandError, migrate, require_current, run};
use serde_json::json;
use tokio::net::TcpListener;
use tower::ServiceExt;
use tower_http::services::{ServeDir, ServeFile};
use uuid::Uuid;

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
    if matches!(args.as_slice(), [command] if command == "migration-plan") {
        let mut modules = maintenance::migrations();
        modules.sort_unstable_by_key(|module| module.module);
        for module in modules {
            for (version, _) in module.steps {
                println!("{}|{version}", module.module);
            }
        }
        return Ok(());
    }
    let config = Config::from_env()?;
    if matches!(args.as_slice(), [command] if command == "validate-config") {
        maintenance::owns_schedule("api")?;
        auth::validate_oidc_config()?;
        kemxtri_api::access::validate_config()?;
        return Ok(());
    }
    if matches!(args.as_slice(), [command] if command == "verify-database") {
        maintenance::owns_schedule("api")?;
        let pool =
            tokio::task::spawn_blocking(move || Pool::connect(&config.database_url)).await??;
        let result = run(&pool, |tx| {
            tx.query_one("SELECT 1", &[])?;
            Ok(())
        })
        .await;
        close(pool).await?;
        return result.map_err(Into::into);
    }
    let import = match args.as_slice() {
        [command, rest @ ..] if command == "import" => Some(import::Args::parse(rest, false)?),
        _ => None,
    };
    let verify = match args.as_slice() {
        [command, rest @ ..] if command == "verify" => Some(import::Args::parse(rest, true)?),
        _ => None,
    };
    let verify_files = matches!(args.as_slice(), [command] if command == "verify-files");
    let migrate_only = matches!(args.as_slice(), [command] if command == "migrate");
    let check_only = matches!(args.as_slice(), [command] if command == "verify-schema");
    let identity = match args.as_slice() {
        [command, user_id, reviewer, case_ref]
            if matches!(
                command.as_str(),
                "issue-oidc-recovery" | "release-oidc-identity" | "unlink-oidc-identity"
            ) =>
        {
            Some((command.as_str(), user_id, reviewer, case_ref))
        }
        _ => None,
    };
    let access = match args.as_slice() {
        [command, rest @ ..]
            if matches!(
                command.as_str(),
                "grant-platform-access"
                    | "revoke-platform-access"
                    | "open-recovery-case"
                    | "verify-recovery-owner"
            ) =>
        {
            Some((command.clone(), rest.to_vec()))
        }
        _ => None,
    };
    let owner = match args.as_slice() {
        [] => None,
        [command, ..] if command == "import" || command == "verify" => None,
        [command] if matches!(command.as_str(), "migrate" | "verify-schema" | "verify-files") => None,
        _ if identity.is_some() || access.is_some() => None,
        [command,email_flag,email,name_flag,name] if command=="create-owner" && email_flag=="--email" && name_flag=="--name" => Some((email,name)),
        _=>return Err("Usage: kemxtri-api [validate-config | verify-database | migrate | verify-schema | create-owner --email <email> --name <name> | issue-oidc-recovery <user-id> <reviewer-id> <case-ref> | release-oidc-identity <user-id> <reviewer-id> <case-ref> | unlink-oidc-identity <user-id> <reviewer-id> <case-ref> | grant-platform-access <user-id> <console.work|studio.work> <reviewer-id> <case-ref> | revoke-platform-access <user-id> <permission> <reviewer-id> <case-ref> | open-recovery-case <user-id> <officer-id> <case-ref> | verify-recovery-owner <user-id> <case-ref> <verifier-id> <passed|failed> | import --sqlite <copy.db> [options] | verify --sqlite <copy.db> [options] | verify-files]".into()),
    };
    let database_url = config.database_url.clone();
    let pool =
        tokio::task::spawn_blocking(move || Pool::connect_with_retry(&database_url)).await??;
    let managed =
        kemxtri_api::config::optional("KEMXTRI_MANAGED_MIGRATIONS").as_deref() == Some("true");
    let check_database = verify.is_none() && !verify_files;
    let pool = tokio::task::spawn_blocking(move || {
        if !check_database {
            return Ok(pool);
        }
        let modules = maintenance::migrations();
        if check_only || (managed && !migrate_only) {
            require_current(&pool, &modules)?;
        } else {
            for entry in migrate(&pool, &modules)? {
                println!("Applied migration {} v{}", entry.module, entry.version);
            }
        }
        Ok::<_, kemxtri_postgres::DbError>(pool)
    })
    .await??;
    if migrate_only || check_only {
        return close(pool).await;
    }

    let result = match (import, verify, identity) {
        (None, None, None) if access.is_some() => {
            let (command, rest) = access.expect("checked");
            access_command(&pool, &command, &rest).await
        }
        (Some(args), ..) => import::run_import(&pool, &config, args).await,
        (None, Some(args), _) => import::run_verify(&pool, &config, args).await,
        (None, None, _) if verify_files => import::verify_files(&pool, &config).await,
        (None, None, Some((command, id, reviewer, case_ref))) => {
            identity_command(&pool, command, id, reviewer, case_ref).await
        }
        (None, None, None) => serve(pool.clone(), config, owner).await,
    };
    close(pool).await?;
    result
}

/// The operator's access commands. A refusal returns an error and changes nothing.
async fn access_command(pool: &Pool, command: &str, rest: &[String]) -> Result<(), BoxError> {
    let usage = || -> BoxError {
        "Usage: grant-platform-access|revoke-platform-access <user-id> <console.work|studio.work> <reviewer-id> <case-ref> | open-recovery-case <user-id> <officer-id> <case-ref> | verify-recovery-owner <user-id> <case-ref> <verifier-id> <passed|failed>".into()
    };
    let done = match (command, rest) {
        ("grant-platform-access", [user, permission, reviewer, case_ref]) => {
            access::grant_platform(
                pool,
                user.clone(),
                permission.clone(),
                reviewer.clone(),
                case_ref.clone(),
            )
            .await?
        }
        ("revoke-platform-access", [user, permission, reviewer, case_ref]) => {
            access::revoke_platform(
                pool,
                user.clone(),
                permission.clone(),
                reviewer.clone(),
                case_ref.clone(),
            )
            .await?
        }
        ("open-recovery-case", [user, officer, case_ref]) => {
            access::open_recovery(pool, user.clone(), officer.clone(), case_ref.clone()).await?
        }
        ("verify-recovery-owner", [user, case_ref, verifier, outcome])
            if matches!(outcome.as_str(), "passed" | "failed") =>
        {
            use access::store::Verification;
            let result = access::record_owner_verification(
                pool,
                user.clone(),
                case_ref.clone(),
                verifier.clone(),
                outcome == "passed",
            )
            .await?;
            if result == Verification::FailureRecorded {
                println!("Failure recorded; access stays closed");
                return Ok(());
            }
            result == Verification::Verified
        }
        _ => return Err(usage()),
    };
    if !done {
        return Err("Refused; nothing changed".into());
    }
    println!("Done");
    Ok(())
}

/// The operator's identity commands. A refusal returns to `main`, which closes
/// the pool before reporting it.
async fn identity_command(
    pool: &Pool,
    command: &str,
    id: &str,
    reviewer: &str,
    case_ref: &str,
) -> Result<(), BoxError> {
    let (id, reviewer, case_ref) = (id.to_owned(), reviewer.to_owned(), case_ref.to_owned());
    match command {
        "issue-oidc-recovery" => {
            let value = auth::store::issue_recovery(pool, id, reviewer, case_ref)
                .await?
                .ok_or("Could not issue recovery code for this legacy account")?;
            println!("{value}");
        }
        "release-oidc-identity" => {
            if !auth::store::release_identity(pool, id, reviewer, case_ref).await? {
                return Err("This account cannot release its identity".into());
            }
            println!("Identity released; the account is disabled");
        }
        _ => {
            if !auth::store::unlink_identity(pool, id, reviewer, case_ref).await? {
                return Err("This account has no identity to unlink".into());
            }
            println!("Identity unlinked; issue a recovery code to link the next one");
        }
    }
    Ok(())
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

    kemxtri_api::access::validate_config()?;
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
        .merge(auth::router(pool.clone(), &config)?)
        .merge(organizer::router(pool.clone(), &config))
        .merge(kemxtri_api::design::router(pool.clone(), &config))
        .merge(kemxtri_api::activities::router(pool.clone(), &config))
        .merge(rest::router(pool.clone(), &config, events.clone()))
        .merge(durable::operations(pool.clone(), events.clone()))
        .merge(notifications::operations(pool.clone()))
        .merge(notifications::webhook_router(pool.clone())?)
        .merge(if durable::compatibility_writer() {
            Router::new()
        } else {
            webhooks::router(pool.clone())
        })
        .route(
            "/api/{*unknown}",
            axum::routing::any(|| async { StatusCode::NOT_FOUND }),
        )
        .layer(middleware::from_fn(log_api_timing));
    let app = Router::new()
        .route("/health", get(health))
        .with_state(pool.clone())
        .merge(api)
        .merge(Router::new().fallback(frontend).with_state(web));
    let listener = TcpListener::bind((config.host, config.port)).await?;
    auth::revoke_pre_cutover_sessions(&pool).await?;
    backups::configure(&config);
    let (stop_refreshes, refresh_stop) = tokio::sync::watch::channel(false);
    let refreshes = tokio::spawn(durable::forward_refreshes(
        pool.clone(),
        events.clone(),
        refresh_stop,
    ));
    let jobs = maintenance::owns_schedule("api")?.then(|| maintenance::spawn(&config, pool, "api"));
    let stop_jobs = jobs.as_ref().map(maintenance::Schedule::stop_signal);
    println!("KEMXTRI listening on {}", listener.local_addr()?);
    let served = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        if let Some(stop) = stop_jobs {
            let _ = stop.send(true);
        }
        events.close();
    })
    .await;
    let _ = stop_refreshes.send(true);
    let _ = refreshes.await;
    if let Some(jobs) = jobs {
        maintenance::stop(jobs).await;
    }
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
        "team": sites.team.as_ref().map(|site| &site.origin),
    }))
}

type HealthError = (StatusCode, Json<CommandError>);

async fn log_api_timing(request: Request, next: Next) -> Response {
    const REQUEST_ID: &str = "x-request-id";
    let started = Instant::now();
    let health_probe = request.uri().path() == "/api/health";
    let mut response = next.run(request).await;
    let request_id = response
        .headers()
        .get(REQUEST_ID)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Uuid::parse_str(value).ok())
        .unwrap_or_else(Uuid::now_v7);
    if health_probe {
        response.headers_mut().entry(REQUEST_ID).or_insert_with(|| {
            header::HeaderValue::from_str(&request_id.to_string())
                .expect("UUIDs are valid header values")
        });
    }
    println!(
        "http scope=api request_id={request_id} status={} duration_ms={} occurred_at_ms={}",
        response.status().as_u16(),
        started.elapsed().as_millis(),
        SystemClock.now_unix_ms()
    );
    response
}

async fn health(State(pool): State<Pool>) -> Result<&'static str, HealthError> {
    run(&pool, |tx| {
        tx.query_one("SELECT 1", &[])?;
        Ok("ok")
    })
    .await
    .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, Json(error)))
}

async fn api_health(state: State<Pool>) -> Result<impl IntoResponse, HealthError> {
    health(state).await?;
    Ok((
        [
            (header::CACHE_CONTROL, "no-store"),
            (
                header::HeaderName::from_static("x-kemxtri-api-release"),
                option_env!("KEMXTRI_BUILD_REVISION").unwrap_or("local"),
            ),
        ],
        Json(json!({"ok":true})),
    ))
}
