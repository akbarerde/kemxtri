//! Internal users, managed by an Owner in Console (Settings → Users). They live
//! in `accounts.users`, which this process owns, so no extra grant is needed.

use std::time::Duration;

use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Tx, error::CommandError};
use serde::Serialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{digest, email, legacy_sessions_allowed, token},
    config::optional,
    rpc::{Actor, Role},
};

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: String,
    pub email: String,
    pub name: String,
    pub role: Role,
    pub disabled: bool,
    /// An invitation was sent and the person has not set a password yet.
    pub invited: bool,
}

const INVITATION_DAYS: i64 = 7;

fn role_text(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Staff => "staff",
    }
}

fn read(row: &postgres::Row) -> Result<UserDto, postgres::Error> {
    let role: Option<String> = row.try_get("role")?;
    Ok(UserDto {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        name: row.try_get("name")?,
        role: if role.as_deref() == Some("owner") {
            Role::Owner
        } else {
            Role::Staff
        },
        disabled: row.try_get("disabled")?,
        invited: row.try_get("invited")?,
    })
}

const COLUMNS: &str =
    "id, email, name, role, disabled, (password IS NULL AND oidc_issuer IS NULL) AS invited";

fn not_found() -> CommandError {
    CommandError::not_found(Message::new("error.users.notFound"))
}

pub fn list(tx: &Tx<'_>) -> Result<Vec<UserDto>, CommandError> {
    let rows = tx.query(
        &format!(
            "SELECT {COLUMNS} FROM accounts.users WHERE kind = 'internal'
             ORDER BY name COLLATE \"C\", email COLLATE \"C\""
        ),
        &[],
    )?;
    Ok(rows.iter().map(read).collect::<Result<_, _>>()?)
}

fn load(tx: &Tx<'_>, id: &str) -> Result<UserDto, CommandError> {
    let row = tx
        .query_opt(
            &format!(
                "SELECT {COLUMNS} FROM accounts.users
                 WHERE id = $1 AND kind = 'internal' FOR UPDATE"
            ),
            &[&id],
        )?
        .ok_or_else(not_found)?;
    Ok(read(&row)?)
}

fn lock_owner_changes(tx: &Tx<'_>) -> Result<(), CommandError> {
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended('kemxtri:owner-changes', 0))",
        &[],
    )?;
    Ok(())
}

fn other_owners(tx: &Tx<'_>, except: &str) -> Result<i64, CommandError> {
    let issuer = optional("OIDC_ISSUER");
    Ok(tx
        .query_one(
            "SELECT COUNT(*) FROM accounts.users
             WHERE kind = 'internal' AND role = 'owner' AND verified AND NOT disabled AND id <> $1
               AND (oidc_issuer = $2 OR ($3 AND oidc_issuer IS NULL AND password IS NOT NULL))",
            &[&except, &issuer, &legacy_sessions_allowed()],
        )?
        .try_get(0)?)
}

fn last_owner() -> CommandError {
    CommandError::validation("role", Message::new("error.users.lastOwner"))
}

pub fn set_role(tx: &Tx<'_>, id: &str, role: Role) -> Result<UserDto, CommandError> {
    lock_owner_changes(tx)?;
    let user = load(tx, id)?;
    if user.role == Role::Owner
        && role != Role::Owner
        && !user.disabled
        && other_owners(tx, id)? == 0
    {
        return Err(last_owner());
    }
    tx.execute(
        "UPDATE accounts.users SET role = $2 WHERE id = $1",
        &[&id, &role_text(role)],
    )?;
    load(tx, id)
}

pub fn set_disabled(tx: &Tx<'_>, id: &str, disabled: bool) -> Result<UserDto, CommandError> {
    lock_owner_changes(tx)?;
    let user = load(tx, id)?;
    if disabled && user.role == Role::Owner && !user.disabled && other_owners(tx, id)? == 0 {
        return Err(last_owner());
    }
    tx.execute(
        "UPDATE accounts.users SET disabled = $2 WHERE id = $1",
        &[&id, &disabled],
    )?;
    if disabled {
        // The next call of a signed-in user answers 401.
        tx.execute("DELETE FROM accounts.sessions WHERE user_id = $1", &[&id])?;
        tx.execute(
            "DELETE FROM accounts.oidc_handoffs WHERE user_id = $1",
            &[&id],
        )?;
    }
    load(tx, id)
}

/// Creates an internal user without a password and mails a set-password link
/// (valid for a week). An invited person who lost the mail is
/// invited again with the same call.
pub fn invite(
    tx: &Tx<'_>,
    _actor: &Actor,
    address: &str,
    name: &str,
    role: Role,
) -> Result<UserDto, CommandError> {
    let address = email(address).ok_or_else(|| {
        CommandError::validation("email", Message::new("error.users.invalidEmail"))
    })?;
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(CommandError::validation(
            "name",
            Message::new("error.users.invalidName"),
        ));
    }
    let existing = tx.query_opt(
        &format!("SELECT {COLUMNS}, kind FROM accounts.users WHERE email = $1 FOR UPDATE"),
        &[&address],
    )?;
    let id = match existing {
        Some(row) => {
            let user = read(&row)?;
            let kind: String = row.try_get("kind")?;
            if kind != "internal" || !user.invited || user.disabled {
                return Err(CommandError::conflict(
                    "email",
                    Message::new("error.users.emailTaken"),
                ));
            }
            tx.execute(
                "UPDATE accounts.users SET name = $2, role = $3 WHERE id = $1",
                &[&user.id, &name, &role_text(role)],
            )?;
            user.id
        }
        None => {
            let id = Uuid::now_v7().to_string();
            tx.execute(
                "INSERT INTO accounts.users(id, email, name, password, verified, kind, role)
                 VALUES ($1, $2, $3, NULL, TRUE, 'internal', $4)",
                &[&id, &address, &name, &role_text(role)],
            )?;
            id
        }
    };
    let value = token();
    tx.execute(
        "DELETE FROM accounts.links WHERE user_id = $1 AND purpose IN ('invite','reset')",
        &[&id],
    )?;
    tx.execute(
        "INSERT INTO accounts.links VALUES ($1, $2, 'invite', now() + make_interval(days => $3::int))",
        &[&digest(&value), &id, &(INVITATION_DAYS as i32)],
    )?;
    let name = name.to_owned();
    tx.after_commit(move || send_invitation(&address, &name, &value));
    load(tx, &id)
}

fn env(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

/// Mails the link on the organizer origin's `/reset-password` page. Without a
/// mail service on a local origin it is printed in the server log, as the
/// account routes do. Called after the commit, so the link already works;
/// the sending itself runs detached.
fn send_invitation(address: &str, name: &str, value: &str) {
    let origin = env("ORGANIZER_ORIGIN").unwrap_or_else(|| "http://localhost:3001".into());
    let link = format!(
        "{}/reset-password?token={value}",
        origin.trim_end_matches('/')
    );
    let local = origin.contains("://localhost") || origin.contains("://127.0.0.1");
    let mail = env("RESEND_API_KEY").zip(env("MAIL_FROM"));
    let (address, name) = (address.to_owned(), name.to_owned());
    std::thread::spawn(move || {
        let subject = "You're invited to KEMXTRI / Anda diundang ke KEMXTRI";
        let body = format!(
            "Hi {name},\n\nSet your KEMXTRI password to sign in to Console and Studio:\n{link}\n\n\
             Halo {name},\n\nAtur kata sandi KEMXTRI Anda untuk masuk ke Console dan Studio:\n{link}\n"
        );
        if let Some((key, from)) = mail {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(10)))
                .build()
                .into();
            let result = agent
                .post("https://api.resend.com/emails")
                .header("Authorization", format!("Bearer {key}"))
                .send_json(
                    json!({ "from": from, "to": address, "subject": subject, "text": body }),
                );
            if result.is_err() {
                eprintln!("Invitation email to {address} failed");
            }
        } else if local {
            println!("[mail] To: {address}\n{subject}\n{link}");
        } else {
            eprintln!("Invitation for {address} not sent: email delivery is not configured");
        }
    });
}
