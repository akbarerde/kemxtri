mod google;
mod oidc;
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

use super::oidc::Provider;
use super::{authenticate, cookie, digest, email, hash_password, password_matches, token};
use crate::config::{Config, Site, Sites, optional};
use crate::local_mail::MailKind;
use crate::notifications::{self, Challenge};
use crate::resend::Locale;

type Error = (StatusCode, Json<serde_json::Value>);
type Reply = Result<Response, Error>;

#[derive(Clone)]
struct AccountState {
    pool: Pool,
    sites: Arc<Sites>,
    trust_proxy: bool,
    google: Option<(Arc<str>, Arc<str>)>,
    oidc: Option<Arc<Provider>>,
    /// Confirms passkey logins and credentials. None until an adapter is configured,
    /// so no login earns MFA evidence.
    identity: Option<Arc<dyn crate::access::provider::IdentityProvider>>,
    team: Option<Site>,
    hashing: Arc<tokio::sync::Semaphore>,
}

pub fn router(pool: Pool, config: &Config) -> Result<Router, String> {
    let state = AccountState {
        pool,
        sites: Arc::new(config.sites.clone()),
        trust_proxy: config.trust_proxy,
        google: optional("GOOGLE_CLIENT_ID")
            .zip(optional("GOOGLE_CLIENT_SECRET"))
            .map(|(id, secret)| (id.into(), secret.into())),
        oidc: Provider::from_env()?.map(Arc::new),
        identity: None,
        team: config.sites.team.clone(),
        hashing: Arc::new(tokio::sync::Semaphore::new(4)),
    };
    Ok(Router::new()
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
        .route("/api/auth/oidc/start", get(oidc::start))
        .route("/api/auth/oidc/activate", post(oidc::activate))
        .route(super::oidc::CALLBACK, get(oidc::callback))
        .route("/api/auth/oidc/native/start", post(oidc::native_start))
        .route("/api/auth/oidc/native/browser", get(oidc::native_browser))
        .route(
            "/api/auth/oidc/native/exchange",
            post(oidc::native_exchange),
        )
        .route("/api/auth/activity", post(oidc::activity))
        .route("/api/auth/oidc/revoke", post(oidc::revoke))
        .layer(DefaultBodyLimit::max(4096))
        .layer(axum::middleware::map_response(
            |mut response: Response| async move {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                response.headers_mut().insert(
                    header::REFERRER_POLICY,
                    HeaderValue::from_static("no-referrer"),
                );
                response
            },
        ))
        .with_state(state))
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
        .or_else(|| {
            let host = headers.get(header::HOST)?.to_str().ok()?;
            state
                .team
                .as_ref()
                .filter(|site| site.host.eq_ignore_ascii_case(host))
        })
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
        "organizer" | "marketplace" => matches!(kind, "attendee" | "organizer" | "organizerStaff"),
        // Any other site (Team) keeps its earlier rule: this change opens nothing there.
        _ => kind == "attendee",
    }
}

#[cfg(test)]
mod tests {
    use super::site_accepts;

    #[test]
    fn password_sign_in_lets_one_account_use_both_sites_but_never_staff() {
        for kind in ["attendee", "organizer", "organizerStaff"] {
            assert!(site_accepts("organizer", kind, false), "{kind}");
            assert!(site_accepts("marketplace", kind, false), "{kind}");
        }
        assert!(!site_accepts("organizer", "internal", false));
        assert!(!site_accepts("marketplace", "internal", false));
        assert!(site_accepts("marketplace", "internal", true));
        assert!(site_accepts("team", "attendee", false));
        assert!(!site_accepts("team", "organizer", false));
        assert!(!site_accepts("team", "internal", false));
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
        "INSERT INTO accounts.sessions (token_hash,user_id,expires_at) VALUES ($1,$2,now()+interval '7 days')",
        &[&digest(&value), &user_id],
    )?;
    Ok(value)
}

async fn options(State(state): State<AccountState>) -> Json<serde_json::Value> {
    let managed = state.oidc.is_some();
    Json(
        json!({ "google": state.google.is_some(), "oidc": managed, "oidcNative": {
        "console": managed, "studio": managed,
    } }),
    )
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
    if !super::legacy_sessions_allowed() {
        return Err(error(StatusCode::CONFLICT, "OIDC_SIGN_IN_REQUIRED"));
    }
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
            "SELECT id,password,verified,disabled,kind FROM accounts.users
             WHERE email=$1 AND oidc_issuer IS NULL FOR UPDATE",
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
    if state.oidc.is_some() {
        return Err(error(StatusCode::CONFLICT, "OIDC_REGISTRATION_REQUIRED"));
    }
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
    let mail = Mail::new(site, &headers);
    run(&state.pool, move |tx| {
        let _permit = permit;
        let id = Uuid::now_v7().to_string();
        Audit::new("anonymous:registration", SystemClock.now_unix_ms())
            .set_context(tx, "email_registration_pending_verification")?;
        let inserted = tx.execute("INSERT INTO accounts.users (id,email,name,password,kind) VALUES ($1,$2,$3,$4,$5) ON CONFLICT(email) DO NOTHING",
            &[&id,&address,&name,&hash_password(&input.credentials.password),&kind])?;
        if inserted == 0 { return Ok(()); }
        let value = issue_link(tx,&id,"verify")?;
        mail.queue(tx, &address, "verify", &value)
    }).await.map_err(internal)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn sign_out(State(state): State<AccountState>, headers: HeaderMap) -> Reply {
    let site = allowed(&state, &headers)?;
    let name = site.cookie_name("kemxtri");
    let credential = super::session_credential(&headers, &name).ok();
    let pending_flows = oidc::web_flow_hashes(site, &headers);
    let origin = site.origin.clone();
    let site_app = oidc::web_app(site).as_str();
    let app = run(&state.pool, move |tx| {
        super::store::cancel_web_flows(tx, &origin, &pending_flows, site_app)?;
        let Some((hash, transport)) = credential else {
            return Ok(None);
        };
        let native = transport == super::policy::SessionTransport::Bearer;
        let deleted = tx.query_opt(
            "DELETE FROM accounts.sessions WHERE token_hash=$1 AND (
                application IS NULL OR ($2 AND application IN ('console','studio'))
                OR (NOT $2 AND application=$3)) RETURNING application",
            &[&hash, &native, &site_app],
        )?;
        if let Some(row) = deleted {
            let app: Option<String> = row.try_get(0)?;
            if let Some(app) = &app {
                tx.execute(
                    "INSERT INTO accounts.oidc_signouts (token_hash, application, origin, expires_at)
                     VALUES ($1,$2,$3,now()+interval '5 minutes')",
                    &[&hash, app, &origin],
                )?;
            }
            return Ok(app.as_deref().and_then(super::policy::SessionApp::from_name));
        }
        // The response may have been lost after Core revoked the session. The
        // same credential can retrieve its provider logout URL during the retry window.
        let receipt = tx.query_opt(
            "SELECT application FROM accounts.oidc_signouts WHERE token_hash=$1 AND origin=$2
             AND expires_at>now() AND (($3 AND application IN ('console','studio'))
                                 OR (NOT $3 AND application=$4))",
            &[&hash, &origin, &native, &site_app],
        )?;
        let app: Option<String> = receipt.map(|row| row.try_get(0)).transpose()?;
        Ok(app.as_deref().and_then(super::policy::SessionApp::from_name))
    }).await.map_err(internal)?;
    let logout = state
        .oidc
        .as_ref()
        .zip(app)
        .and_then(|(provider, app)| provider.logout_url(app, &site.origin));
    Ok(session_response(
        site,
        "",
        json!({ "ok": true, "logoutUrl": logout.map(|url| url.to_string()) }),
    ))
}

/// Lifetime of the verification and reset links, and of the email that carries them.
const LINK_SECONDS: i64 = 3600;

fn issue_link(tx: &Tx<'_>, id: &str, purpose: &str) -> Result<String, CommandError> {
    let value = token();
    tx.execute(
        "DELETE FROM accounts.links WHERE user_id=$1 AND purpose=$2",
        &[&id, &purpose],
    )?;
    tx.execute(
        "INSERT INTO accounts.links VALUES ($1,$2,$3,now()+make_interval(secs => $4))",
        &[&digest(&value), &id, &purpose, &(LINK_SECONDS as f64)],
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
    let mail = Mail::new(site, &headers);
    run(&state.pool, move |tx| {
        let row = tx.query_opt(
            "SELECT id FROM accounts.users WHERE email=$1 AND NOT disabled AND oidc_issuer IS NULL
             AND (($2='reset' AND (kind<>'internal' OR password IS NOT NULL))
                  OR ($2='verify' AND NOT verified)) FOR UPDATE",
            &[&email, &purpose],
        )?;
        if let Some(row) = row {
            let value = issue_link(tx, row.try_get(0)?, purpose)?;
            mail.queue(tx, &email, purpose, &value)?;
        }
        Ok(())
    })
    .await
    .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn consume(tx: &Tx<'_>, value: &str, purpose: &str) -> Result<Option<String>, CommandError> {
    let hash = digest(value);
    let owner = tx.query_opt(
        "SELECT u.id FROM accounts.users u JOIN accounts.links l ON l.user_id=u.id
         WHERE l.token_hash=$1 AND l.purpose=$2 AND l.expires_at>now() AND NOT u.disabled
               AND u.oidc_issuer IS NULL
               AND ($2<>'invite' OR (u.kind='internal' AND u.password IS NULL))
               AND ($2<>'reset' OR u.kind<>'internal' OR u.password IS NOT NULL)
         FOR UPDATE OF u",
        &[&hash, &purpose],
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
        let (id, reason, recovery_required) = if let Some(id) = consume(tx, &input.token, "invite")? {
            (id, "staff_invitation_accepted", false)
        } else if let Some(id) = consume(tx, &input.token, "reset")? {
            (id, "password_reset", true)
        } else {
            return Ok(false);
        };
        Audit::new(&id, SystemClock.now_unix_ms()).set_context(tx, reason)?;
        tx.execute(
            "UPDATE accounts.users SET password=$2,verified=true,legacy_password_recovery_required=$3 WHERE id=$1",
            &[&id, &hash_password(&input.new_password), &recovery_required],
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

/// What the account emails need from the request: the site's origin and the language cookie.
struct Mail {
    origin: String,
    locale: Locale,
}

impl Mail {
    fn new(site: &Site, headers: &HeaderMap) -> Self {
        Self {
            origin: site.origin.clone(),
            locale: if cookie(headers, "lang") == Some("en") {
                Locale::English
            } else {
                Locale::Indonesian
            },
        }
    }

    /// Queues the verification or reset email in the transaction that issued the link.
    /// The Worker sends it, so the response never reveals whether an email exists.
    fn queue(
        &self,
        tx: &Tx<'_>,
        address: &str,
        purpose: &str,
        value: &str,
    ) -> Result<(), CommandError> {
        let (kind, path) = if purpose == "verify" {
            (MailKind::Verification, "/api/auth/verify-email")
        } else {
            (MailKind::PasswordReset, "/reset-password")
        };
        let link = format!("{}{path}?token={value}", self.origin);
        notifications::enqueue(
            tx,
            &Challenge {
                kind,
                locale: self.locale,
                recipient: address,
                link: &link,
                name: "",
                token_hash: &digest(value),
                lifetime_seconds: LINK_SECONDS,
            },
        )?;
        Ok(())
    }
}
