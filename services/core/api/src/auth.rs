mod routes;
pub use routes::router;

use axum::http::{HeaderMap, header};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use kemxtri_postgres::{ModuleMigrations, Pool, Tx, error::CommandError, run};
use scrypt::{Params, scrypt};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

use crate::rpc::{Actor, Role, UserKind};

pub const MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "accounts",
    schema: "accounts",
    steps: &[(1, include_str!("auth/schema.sql"))],
};

pub fn token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

pub fn digest(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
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
    let value = if headers.contains_key(header::AUTHORIZATION) {
        bearer(headers)
    } else {
        cookie(headers, cookie_name).filter(|value| valid_token(value))
    }
    .ok_or_else(CommandError::signed_out)?;
    let row = tx
        .query_opt(
            "SELECT u.id, u.kind, u.role, u.name, u.email FROM accounts.sessions s
         JOIN accounts.users u ON u.id = s.user_id
         WHERE s.token_hash = $1 AND expires_at > now() AND u.verified AND NOT u.disabled",
            &[&digest(value)],
        )?
        .ok_or_else(CommandError::signed_out)?;
    let device_id = headers
        .get("x-device-id")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|id| id.to_string());
    actor_from_account(&row, device_id)
}

pub(crate) fn studio_review_origin(
    tx: &Tx<'_>,
    user_id: &str,
    device_id: Option<String>,
) -> Result<Option<Actor>, CommandError> {
    tx.query_opt(
        "SELECT id, kind, role, name, email FROM accounts.users
         WHERE id = $1 AND kind = 'internal' AND verified AND NOT disabled FOR SHARE",
        &[&user_id],
    )?
    .map(|row| actor_from_account(&row, device_id))
    .transpose()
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
