mod oidc;
pub mod policy;
mod routes;
pub mod store;
pub use routes::router;

pub fn validate_oidc_config() -> Result<(), String> {
    oidc::Provider::from_env().map(|_| ())
}

use axum::http::{HeaderMap, header};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use kemxtri_postgres::{ModuleMigrations, Pool, Tx, error::CommandError, run};
use scrypt::{Params, scrypt};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

use crate::config::optional;
use crate::rpc::{Actor, Role, UserKind};
use policy::{SessionApp, SessionTransport};

pub const MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "accounts",
    schema: "accounts",
    steps: &[
        (1, include_str!("auth/schema.sql")),
        (2, include_str!("auth/oidc.sql")),
        (3, include_str!("auth/oidc_next.sql")),
    ],
};

pub fn token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

pub fn digest(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub(crate) fn legacy_sessions_allowed() -> bool {
    optional("OIDC_ISSUER").is_none()
        || optional("OIDC_ALLOW_LEGACY_SESSIONS").as_deref() == Some("true")
}

pub async fn revoke_pre_cutover_sessions(pool: &Pool) -> Result<(), CommandError> {
    if !legacy_sessions_allowed() {
        run(pool, |tx| {
            tx.execute(
                "DELETE FROM accounts.sessions WHERE application IS NULL",
                &[],
            )?;
            Ok(())
        })
        .await?;
    }
    Ok(())
}

pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let (scheme, value) = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    (scheme.eq_ignore_ascii_case("Bearer") && valid_token(value)).then_some(value)
}

fn valid_token(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|h| h.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .find_map(|(key, value)| (key == name).then_some(value))
}

/// Authenticates a bearer token, or else the session cookie named `cookie_name`.
pub fn authenticate(
    tx: &Tx<'_>,
    headers: &HeaderMap,
    cookie_name: &str,
) -> Result<Actor, CommandError> {
    let app = if headers.contains_key(header::AUTHORIZATION) {
        None
    } else if cookie_name.ends_with("-organizer") {
        Some(SessionApp::Organizer)
    } else if cookie_name.ends_with("-marketplace") {
        Some(SessionApp::Main)
    } else if cookie_name.ends_with("-team") {
        Some(SessionApp::Team)
    } else {
        None
    };
    authenticate_app(tx, headers, cookie_name, app)
}

pub(crate) fn authenticate_app(
    tx: &Tx<'_>,
    headers: &HeaderMap,
    cookie_name: &str,
    app: Option<SessionApp>,
) -> Result<Actor, CommandError> {
    let (hash, transport) = session_credential(headers, cookie_name)?;
    let row = tx
        .query_opt(
            "SELECT u.id, u.kind, u.role, u.name, u.email, s.application,
                    s.authenticated_at, s.last_activity_at, clock_timestamp() AS checked_at
             FROM accounts.sessions s JOIN accounts.users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND expires_at > now() AND u.verified AND NOT u.disabled
                   AND (s.application IS NOT NULL OR u.oidc_issuer IS NULL)",
            &[&hash],
        )?
        .ok_or_else(CommandError::signed_out)?;
    if let Some(name) = row.try_get::<_, Option<String>>("application")? {
        let recorded = SessionApp::from_name(&name).ok_or_else(CommandError::signed_out)?;
        if recorded.profile().transport != transport
            || !recorded.accepts(
                recorded,
                row.try_get("authenticated_at")?,
                row.try_get("last_activity_at")?,
                row.try_get("checked_at")?,
            )
        {
            return Err(CommandError::signed_out());
        }
        if app.is_some_and(|expected| recorded != expected) {
            return Err(CommandError::forbidden());
        }
    } else if !legacy_sessions_allowed() {
        return Err(CommandError::signed_out());
    }
    let device_id = headers
        .get("x-device-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|id| id.to_string());
    let actor = actor_from_account(&row, device_id)?;
    crate::access::enforce(tx, &hash, &actor)?;
    Ok(actor)
}

pub(crate) fn studio_review_origin(
    tx: &Tx<'_>,
    user_id: &str,
    device_id: Option<String>,
) -> Result<Option<Actor>, CommandError> {
    studio_review_origin_if(crate::access::enforcement_enabled(), tx, user_id, device_id)
}

/// The account a reviewed Studio replay runs as, with the access mode given. It must be
/// an active internal account and, while access is enforced, hold `studio.work`.
pub fn studio_review_origin_if(
    enabled: bool,
    tx: &Tx<'_>,
    user_id: &str,
    device_id: Option<String>,
) -> Result<Option<Actor>, CommandError> {
    let Some(row) = tx.query_opt(
        "SELECT id, kind, role, name, email FROM accounts.users
         WHERE id = $1 AND kind = 'internal' AND verified AND NOT disabled FOR SHARE",
        &[&user_id],
    )?
    else {
        return Ok(None);
    };
    if !crate::access::replay_origin_allowed_if(enabled, tx, user_id)? {
        return Ok(None);
    }
    actor_from_account(&row, device_id).map(Some)
}

fn actor_from_account(
    row: &postgres::Row,
    device_id: Option<String>,
) -> Result<Actor, CommandError> {
    let kind = match row.try_get("kind")? {
        "internal" => UserKind::Internal,
        "organizer" => UserKind::Organizer,
        "organizerStaff" => UserKind::OrganizerStaff,
        "attendee" => UserKind::Attendee,
        _ => return Err(CommandError::signed_out()),
    };
    let role = match row.try_get("role")? {
        Some("owner") => Some(Role::Owner),
        Some("staff") => Some(Role::Staff),
        None => None,
        _ => return Err(CommandError::signed_out()),
    };
    Ok(Actor {
        user_id: row.try_get("id")?,
        kind,
        role,
        device_id,
        name: row.try_get("name")?,
        email: row.try_get("email")?,
    })
}

pub(super) fn session_credential(
    headers: &HeaderMap,
    cookie_name: &str,
) -> Result<(String, SessionTransport), CommandError> {
    let (value, transport) = if headers.contains_key(header::AUTHORIZATION) {
        (bearer(headers), SessionTransport::Bearer)
    } else {
        (
            cookie(headers, cookie_name).filter(|value| valid_token(value)),
            SessionTransport::HostCookie,
        )
    };
    Ok((
        digest(value.ok_or_else(CommandError::signed_out)?),
        transport,
    ))
}

fn derive_password(password: &str, salt: &str) -> [u8; 64] {
    let mut output = [0; 64];
    let password: String = password.nfkc().collect();
    scrypt(
        password.as_bytes(),
        salt.as_bytes(),
        &Params::new(14, 16, 1, 64).expect("scrypt parameters"),
        &mut output,
    )
    .expect("fixed-length output");
    output
}

fn hash_password(password: &str) -> String {
    let salt = hex::encode(rand::random::<[u8; 16]>());
    format!("{salt}:{}", hex::encode(derive_password(password, &salt)))
}

fn password_matches(password: &str, stored: Option<&str>) -> bool {
    let (salt, hash) = stored
        .and_then(|hash| hash.split_once(':'))
        .unwrap_or(("00000000000000000000000000000000", ""));
    let expected = derive_password(password, salt);
    stored.is_some() && bool::from(hex::encode(expected).as_bytes().ct_eq(hash.as_bytes()))
}

pub(crate) fn email(value: &str) -> Option<String> {
    let value = value.trim();
    let (local, domain) = value.split_once('@')?;
    (value.len() <= 80
        && value.is_ascii()
        && !local.is_empty()
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && local
            .bytes()
            .all(|b| b.is_ascii_graphic() && !matches!(b, b'@' | b'<' | b'>' | b'"')))
    .then(|| value.to_ascii_lowercase())
}

/// The email and name `create-owner` accepts, or why not.
pub fn owner_details(email_input: &str, name: &str) -> Result<(String, String), String> {
    let email = email(email_input).ok_or("Enter a valid email address.")?;
    let name = name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("Owner name must contain 1–80 characters.".into());
    }
    Ok((email, name))
}

/// Inserts the Owner on the caller's transaction; the generated password,
/// or `None` when the email already has an account.
pub fn insert_owner(tx: &Tx<'_>, email: &str, name: &str) -> Result<Option<String>, CommandError> {
    let password = token();
    let inserted = tx.execute(
        "INSERT INTO accounts.users(id,email,name,password,verified,kind,role)
         VALUES ($1,$2,$3,$4,true,'internal','owner') ON CONFLICT (email) DO NOTHING",
        &[
            &Uuid::now_v7().to_string(),
            &email,
            &name,
            &hash_password(&password),
        ],
    )?;
    Ok((inserted == 1).then_some(password))
}

pub async fn create_owner(pool: &Pool, email_input: &str, name: &str) -> Result<String, String> {
    let (email, name) = owner_details(email_input, name)?;
    run(pool, move |tx| insert_owner(tx, &email, &name))
        .await
        .map_err(|error| error.to_string())?
        .ok_or("An account with this email already exists.".into())
}
