mod google;
use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use serde::Deserialize;
use serde_json::json;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use uuid::Uuid;

use super::{authenticate, bearer, cookie, digest, email, hash_password, password_matches, token};
use crate::config::{Config, Site, Sites, optional};

type Error = (StatusCode, Json<serde_json::Value>);
type Reply = Result<Response, Error>;

#[derive(Clone)]
struct AccountState {
    pool: Pool,
    sites: Arc<Sites>,
    trust_proxy: bool,
    mail: Option<(Arc<str>, Arc<str>)>,
    google: Option<(Arc<str>, Arc<str>)>,
    hashing: Arc<tokio::sync::Semaphore>,
}

pub fn router(pool: Pool, config: &Config) -> Router {
    let state = AccountState {
        pool,
        sites: Arc::new(config.sites.clone()),
        trust_proxy: config.trust_proxy,
        mail: optional("RESEND_API_KEY")
            .zip(optional("MAIL_FROM"))
            .map(|(key, from)| (key.into(), from.into())),
        google: optional("GOOGLE_CLIENT_ID")
            .zip(optional("GOOGLE_CLIENT_SECRET"))
            .map(|(id, secret)| (id.into(), secret.into())),
        hashing: Arc::new(tokio::sync::Semaphore::new(4)),
    };
    Router::new()
        .route("/api/auth/options", get(options))
        .route("/api/auth/get-session", get(session))
        .route("/api/auth/sign-in/email", post(sign_in))
        .route("/api/auth/sign-up/email", post(sign_up))
        .route("/api/auth/sign-out", post(sign_out))
        .route("/api/auth/request-password-reset", post(request_reset))
        .route(
            "/api/auth/send-verification-email",
            post(request_verification),
        )
        .route("/api/auth/reset-password", post(reset_password))
        .route("/api/auth/verify-email", get(verify_email))
        .route("/api/auth/google", get(google::start))
        .route("/api/auth/callback/google", get(google::callback))
        .layer(DefaultBodyLimit::max(4096))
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

fn error(status: StatusCode, code: &'static str) -> Error {
    (status, Json(json!({ "code": code })))
}

fn internal(error_value: impl std::fmt::Display) -> Error {
    eprintln!("Account operation failed: {error_value}");
    error(StatusCode::INTERNAL_SERVER_ERROR, "AUTH_FAILED")
}

fn invalid() -> Error {
    error(StatusCode::UNPROCESSABLE_ENTITY, "INVALID_INPUT")
}

/// The site the request was addressed to.
fn site<'a>(state: &'a AccountState, headers: &HeaderMap) -> Result<&'a Site, Error> {
    state
        .sites
        .resolve(headers)
        .ok_or_else(|| error(StatusCode::FORBIDDEN, "INVALID_ORIGIN"))
}

/// Resolves the site and rejects a cross-origin request.
fn allowed<'a>(state: &'a AccountState, headers: &HeaderMap) -> Result<&'a Site, Error> {
    let site = site(state, headers)?;
    let origin = headers.get(header::ORIGIN);
    if origin.is_some_and(|value| value.as_bytes() != site.origin.as_bytes())
        || origin.is_none() && headers.contains_key(header::COOKIE)
    {
        return Err(error(StatusCode::FORBIDDEN, "INVALID_ORIGIN"));
    }
    Ok(site)
}

/// The account kind created on a site.
fn kind_for(site: &Site) -> &'static str {
    if site.name == "organizer" {
        "organizer"
    } else {
        "attendee"
    }
}

/// Whether an account of `kind` may sign in on the site. Native apps (Console,
/// Studio, Venue) send no `Origin` and may sign in with any kind of account.
fn site_accepts(site_name: &str, kind: &str, native: bool) -> bool {
    if native {
        return true;
    }
    match site_name {
        "organizer" => matches!(kind, "organizer" | "organizerStaff"),
        _ => kind == "attendee",
    }
}

async fn limit(state: &AccountState, peer: SocketAddr, headers: &HeaderMap) -> Result<(), Error> {
    let ip = if state.trust_proxy {
        headers
            .get("x-client-ip")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<std::net::IpAddr>().ok())
            .unwrap_or(peer.ip())
    } else {
        peer.ip()
    };
    let key = ip.to_string();
    let count = run(&state.pool, move |tx| {
        let row = tx.query_one(
            "INSERT INTO accounts.attempts AS a(key,count,until) VALUES ($1,1,now()+interval '1 minute')
             ON CONFLICT (key) DO UPDATE SET count=CASE WHEN a.until <= now() THEN 1 ELSE LEAST(a.count+1,21) END,
             until=CASE WHEN a.until <= now() THEN EXCLUDED.until ELSE a.until END RETURNING count",
            &[&key],
        )?;
        Ok(row.try_get::<_, i32>(0)?)
    }).await.map_err(internal)?;
    if count > 20 {
        return Err(error(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMIT"));
    }
    Ok(())
}

async fn hashing(state: &AccountState) -> Result<tokio::sync::OwnedSemaphorePermit, Error> {
    tokio::time::timeout(
        Duration::from_secs(2),
        state.hashing.clone().acquire_owned(),
    )
    .await
    .ok()
    .and_then(Result::ok)
    .ok_or_else(|| error(StatusCode::TOO_MANY_REQUESTS, "RATE_LIMIT"))
}

fn session_response(site: &Site, value: &str, body: serde_json::Value) -> Response {
    let mut response = Json(body).into_response();
    set_cookie(
        site,
        &mut response,
        "kemxtri",
        value,
        if value.is_empty() { 0 } else { 604800 },
    );
    response
}

fn set_cookie(site: &Site, response: &mut Response, name: &str, value: &str, max_age: u32) {
    let secure = if site.secure { "; Secure" } else { "" };
    let name = site.cookie_name(name);
    let value =
        format!("{name}={value}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}");
    response.headers_mut().append(
        header::SET_COOKIE,
        value.parse().expect("cookie-safe token"),
    );
}

fn create_session(tx: &Tx<'_>, user_id: &str) -> Result<String, CommandError> {
    let value = token();
    tx.execute(
        "INSERT INTO accounts.sessions VALUES ($1,$2,now()+interval '7 days')",
        &[&digest(&value), &user_id],
    )?;
    Ok(value)
}

async fn options(State(state): State<AccountState>) -> Json<serde_json::Value> {
    Json(json!({ "google": state.google.is_some() }))
}

async fn session(State(state): State<AccountState>, headers: HeaderMap) -> Reply {
    let cookie_name = site(&state, &headers)?.cookie_name("kemxtri");
    let actor = run(&state.pool, move |tx| {
        match authenticate(tx, &headers, &cookie_name) {
            Ok(actor) => Ok(Some(actor)),
            Err(CommandError::Unauthorized { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    })
    .await
    .map_err(internal)?;
    Ok(Json(actor.map(|actor| json!({ "user": { "id": actor.user_id, "name": actor.name, "email": actor.email } }))).into_response())
}

#[derive(Deserialize)]
struct Credentials {
    email: String,
    password: String,
}
#[derive(Deserialize)]
struct Signup {
    name: String,
    #[serde(flatten)]
    credentials: Credentials,
}
#[derive(Deserialize)]
struct Address {
    email: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reset {
    new_password: String,
    token: String,
}
#[derive(Deserialize)]
struct Verify {
    token: Option<String>,
}

fn check_password(password: &str) -> Result<(), Error> {
    if password.chars().count() < 8 {
        return Err(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "PASSWORD_TOO_SHORT",
        ));
    }
    if password.chars().count() > 128 {
        return Err(invalid());
    }
    Ok(())
}

async fn sign_in(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Credentials>,
) -> Reply {
    let site = allowed(&state, &headers)?;
    limit(&state, peer, &headers).await?;
    let email = email(&input.email).ok_or_else(invalid)?;
    if input.password.chars().count() > 128 {
        return Err(invalid());
    }
    let permit = hashing(&state).await?;
    let site_name = site.name;
    let native = !headers.contains_key(header::ORIGIN);
    let result = run(&state.pool, move |tx| {
        let _permit = permit;
        let row = tx.query_opt(
            "SELECT id,password,verified,disabled,kind FROM accounts.users WHERE email=$1 FOR UPDATE",
            &[&email],
        )?;
        let stored = row
            .as_ref()
            .map(|row| row.try_get::<_, Option<String>>(1))
            .transpose()?
            .flatten();
        if !password_matches(&input.password, stored.as_deref()) {
            return Ok(Err("INVALID_EMAIL_OR_PASSWORD"));
        }
        let Some(row) = row else {
            return Ok(Err("INVALID_EMAIL_OR_PASSWORD"));
        };
        if row.try_get::<_, bool>(3)? || !site_accepts(site_name, row.try_get(4)?, native) {
            return Ok(Err("INVALID_EMAIL_OR_PASSWORD"));
        }
        if !row.try_get::<_, bool>(2)? {
            return Ok(Err("EMAIL_NOT_VERIFIED"));
        }
        Ok(Ok(create_session(tx, row.try_get(0)?)?))
    })
    .await
    .map_err(internal)?;
    let value = result.map_err(|code| error(StatusCode::UNAUTHORIZED, code))?;
    let body = if headers.contains_key(header::ORIGIN) {
        json!({ "ok": true })
    } else {
        json!({ "token": value })
    };
    Ok(session_response(site, &value, body))
}

async fn sign_up(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Signup>,
) -> Reply {
    let site = allowed(&state, &headers)?;
    limit(&state, peer, &headers).await?;
    let email = email(&input.credentials.email).ok_or_else(invalid)?;
    let name = input.name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(invalid());
    }
    check_password(&input.credentials.password)?;
    let permit = hashing(&state).await?;
    let address = email.clone();
    let kind = kind_for(site);
    let link = run(&state.pool, move |tx| {
        let _permit = permit;
        let id = Uuid::now_v7().to_string();
        Audit::new("anonymous:registration", SystemClock.now_unix_ms())
            .set_context(tx, "email_registration_pending_verification")?;
        let inserted = tx.execute("INSERT INTO accounts.users (id,email,name,password,kind) VALUES ($1,$2,$3,$4,$5) ON CONFLICT(email) DO NOTHING",
            &[&id,&address,&name,&hash_password(&input.credentials.password),&kind])?;
        if inserted == 0 { return Ok(None); }
        issue_link(tx,&id,"verify").map(Some)
    }).await.map_err(internal)?;
    deliver(&state, site, &headers, email, "verify", link);
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn sign_out(State(state): State<AccountState>, headers: HeaderMap) -> Reply {
    let site = allowed(&state, &headers)?;
    let name = site.cookie_name("kemxtri");
    if let Some(value) = bearer(&headers)
        .or_else(|| cookie(&headers, &name))
        .map(digest)
    {
        run(&state.pool, move |tx| {
            tx.execute(
                "DELETE FROM accounts.sessions WHERE token_hash=$1",
                &[&value],
            )?;
            Ok(())
        })
        .await
        .map_err(internal)?;
    }
    Ok(session_response(site, "", json!({ "ok": true })))
}

fn issue_link(tx: &Tx<'_>, id: &str, purpose: &str) -> Result<String, CommandError> {
    let value = token();
    tx.execute(
        "DELETE FROM accounts.links WHERE user_id=$1 AND purpose=$2",
        &[&id, &purpose],
    )?;
    tx.execute(
        "INSERT INTO accounts.links VALUES ($1,$2,$3,now()+interval '1 hour')",
        &[&digest(&value), &id, &purpose],
    )?;
    Ok(value)
}

async fn request_reset(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Address>,
) -> Reply {
    request_link(state, peer, headers, input, "reset").await
}

async fn request_verification(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Address>,
) -> Reply {
    request_link(state, peer, headers, input, "verify").await
}

async fn request_link(
    state: AccountState,
    peer: SocketAddr,
    headers: HeaderMap,
    input: Address,
    purpose: &'static str,
) -> Reply {
    let site = allowed(&state, &headers)?;
    limit(&state, peer, &headers).await?;
    let email = email(&input.email).ok_or_else(invalid)?;
    let address = email.clone();
    let link = run(&state.pool, move |tx| {
        let row = tx.query_opt("SELECT id FROM accounts.users WHERE email=$1 AND NOT disabled AND ($2='reset' OR NOT verified) FOR UPDATE", &[&address,&purpose])?;
        row.map(|row| issue_link(tx,row.try_get(0)?,purpose)).transpose()
    }).await.map_err(internal)?;
    deliver(&state, site, &headers, email, purpose, link);
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn consume(tx: &Tx<'_>, value: &str, purpose: &str) -> Result<Option<String>, CommandError> {
    let hash = digest(value);
    let owner = tx.query_opt(
        "SELECT u.id FROM accounts.users u JOIN accounts.links l ON l.user_id=u.id
         WHERE l.token_hash=$1 AND l.purpose=$2 AND l.expires_at>now() AND NOT u.disabled FOR UPDATE OF u",
        &[&hash,&purpose],
    )?;
    let Some(owner) = owner else {
        return Ok(None);
    };
    let id: String = owner.try_get(0)?;
    let removed = tx.execute(
        "DELETE FROM accounts.links WHERE token_hash=$1 AND purpose=$2 AND expires_at>now()",
        &[&hash, &purpose],
    )?;
    Ok((removed == 1).then_some(id))
}

async fn verify_email(State(state): State<AccountState>, Query(input): Query<Verify>) -> Reply {
    let verified = if let Some(value) = input.token.filter(|value| super::valid_token(value)) {
        run(&state.pool, move |tx| {
            let Some(id) = consume(tx, &value, "verify")? else {
                return Ok(false);
            };
            Audit::new(&id, SystemClock.now_unix_ms()).set_context(tx, "email_verification")?;
            tx.execute(
                "UPDATE accounts.users SET verified=true WHERE id=$1",
                &[&id],
            )?;
            Ok(true)
        })
        .await
        .map_err(internal)?
    } else {
        false
    };
    Ok(Redirect::to(if verified {
        "/verify-email?verified=true"
    } else {
        "/verify-email?error=invalid"
    })
    .into_response())
}

async fn reset_password(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<Reset>,
) -> Reply {
    allowed(&state, &headers)?;
    limit(&state, peer, &headers).await?;
    check_password(&input.new_password)?;
    let permit = hashing(&state).await?;
    let reset = run(&state.pool, move |tx| {
        let _permit = permit;
        let Some(id) = consume(tx, &input.token, "reset")? else {
            return Ok(false);
        };
        Audit::new(&id, SystemClock.now_unix_ms()).set_context(tx, "password_reset")?;
        tx.execute(
            "UPDATE accounts.users SET password=$2,verified=true WHERE id=$1",
            &[&id, &hash_password(&input.new_password)],
        )?;
        tx.execute("DELETE FROM accounts.sessions WHERE user_id=$1", &[&id])?;
        tx.execute("DELETE FROM accounts.links WHERE user_id=$1", &[&id])?;
        Ok(true)
    })
    .await
    .map_err(internal)?;
    if !reset {
        return Err(error(StatusCode::UNPROCESSABLE_ENTITY, "INVALID_TOKEN"));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn deliver(
    state: &AccountState,
    site: &Site,
    headers: &HeaderMap,
    email: String,
    purpose: &str,
    value: Option<String>,
) {
    let Some(value) = value else {
        return;
    };
    let english = cookie(headers, "lang") == Some("en");
    let (path, subject, body) = match (purpose, english) {
        ("verify", true) => (
            "/api/auth/verify-email",
            "Verify your KEMXTRI email address",
            "Confirm your KEMXTRI email address",
        ),
        ("verify", false) => (
            "/api/auth/verify-email",
            "Verifikasi alamat email KEMXTRI Anda",
            "Konfirmasi alamat email KEMXTRI Anda",
        ),
        (_, true) => (
            "/reset-password",
            "Reset your KEMXTRI password",
            "Reset your KEMXTRI password",
        ),
        (_, false) => (
            "/reset-password",
            "Atur ulang kata sandi KEMXTRI",
            "Atur ulang kata sandi KEMXTRI Anda",
        ),
    };
    let link = format!("{}{path}?token={value}", site.origin);
    let mail = state.mail.clone();
    let local = site.is_local();
    // Detached, so the response time doesn't reveal whether an email was sent.
    let delivery = tokio::task::spawn_blocking(move || {
        if let Some((key, from)) = mail {
            google::agent().post("https://api.resend.com/emails")
                .header("Authorization", format!("Bearer {key}"))
                .send_json(json!({ "from": from.as_ref(), "to": email, "subject": subject, "text": format!("{body}\n\n{link}") }))
                .map_err(|_| "Resend request failed")?;
        } else if local {
            println!("[mail] To: {email}\n{subject}\n{link}");
        } else {
            return Err("Email delivery is not configured");
        }
        Ok(())
    });
    tokio::spawn(async move {
        if !matches!(delivery.await, Ok(Ok(()))) {
            eprintln!("KEMXTRI account email delivery failed");
        }
    });
}
