use axum::http::{HeaderMap, header};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use kemxtri_pg::{Tx, error::CommandError};
use percent_encoding::percent_decode_str;
use sha2::Sha256;
use uuid::Uuid;

use crate::rpc::{Actor, Role, UserKind};

pub fn actor(tx: &Tx<'_>, bearer: &str, device_id: Option<&str>) -> Result<Actor, CommandError> {
    let row = tx
        .query_opt(
            "SELECT u.id, u.kind, u.role, u.name, u.email
             FROM auth.session s JOIN auth.\"user\" u ON u.id = s.user_id
             WHERE s.token = $1 AND s.expires_at > now() AND NOT u.disabled",
            &[&bearer],
        )?
        .ok_or_else(CommandError::signed_out)?;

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
    let device_id = device_id
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(|id| id.to_string());
    Ok(Actor {
        user_id: row.try_get("id")?,
        kind,
        role,
        device_id,
        name: row.try_get("name")?,
        email: row.try_get("email")?,
    })
}

pub(crate) fn authenticate(
    tx: &Tx<'_>,
    headers: &HeaderMap,
    secret: &str,
) -> Result<Actor, CommandError> {
    let authorization = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok());
    let token = authorization
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("Bearer"))
        .and_then(|(_, value)| session_token(value.trim(), secret))
        .ok_or_else(CommandError::signed_out)?;
    let device_id = headers
        .get("x-device-id")
        .and_then(|value| value.to_str().ok());
    actor(tx, &token, device_id)
}

fn session_token(bearer: &str, secret: &str) -> Option<String> {
    if bearer.len() > 256 {
        return None;
    }
    // The sign-in body returns the stored token. Better Auth's header is a signed cookie.
    let decoded = percent_decode_str(bearer).decode_utf8().ok()?;
    let raw = if let Some((value, signature)) = decoded.split_once('.') {
        let signature = STANDARD.decode(signature).ok()?;
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
        mac.update(value.as_bytes());
        mac.verify_slice(&signature).ok()?;
        value
    } else {
        bearer
    };
    (raw.len() == 32 && raw.bytes().all(|byte| byte.is_ascii_alphanumeric())).then(|| raw.into())
}
