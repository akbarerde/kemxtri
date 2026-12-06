//! F01-07: effective permissions, MFA evidence and owner recovery.
//!
//! `policy` decides from facts. `store` loads and changes those facts in PostgreSQL.
//! `provider` is the boundary to the identity provider, which supplies credential
//! inventory and performs revocation. Legacy `kind` and `role` never grant access.

pub mod policy;
pub mod provider;
pub mod store;

use kemxtri_postgres::{ModuleMigrations, Pool, Tx, error::CommandError, run};

use crate::{
    auth::policy::SessionApp,
    config::optional,
    rpc::{Actor, UserKind},
};
use policy::Action;

pub const MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "identity_access",
    schema: "system",
    steps: &[(1, include_str!("access/access.sql"))],
};

/// `ACCESS_ENFORCEMENT=true` makes Console and Studio work require a platform grant
/// and passkey proof. While unset, existing clients keep today's access.
pub fn enforcement_enabled() -> bool {
    optional("ACCESS_ENFORCEMENT").as_deref() == Some("true")
}

pub fn validate_config() -> Result<(), String> {
    match optional("ACCESS_ENFORCEMENT").as_deref() {
        None | Some("true") | Some("false") => Ok(()),
        Some(_) => Err("ACCESS_ENFORCEMENT must be true, false or empty".into()),
    }
}

/// The permission the staff app needs. Studio and Console are separate grants.
fn work_action(app: Option<SessionApp>) -> Action {
    if app == Some(SessionApp::Studio) {
        Action::StudioWork
    } else {
        Action::ConsoleWork
    }
}

/// Applies the effective-permission decision to a request that authentication has
/// already resolved. Called from `auth::authenticate_app`, so RPC, bundle, backup and
/// stream routes share it. A no-op while enforcement is off.
pub(crate) fn enforce(tx: &Tx<'_>, token_hash: &str, actor: &Actor) -> Result<(), CommandError> {
    enforce_if(enforcement_enabled(), tx, token_hash, actor)
}

/// `enforce` with the mode given, so both modes can be exercised in one process. The
/// permission follows the app the session was issued for, never what the caller claims.
pub fn enforce_if(
    enabled: bool,
    tx: &Tx<'_>,
    token_hash: &str,
    actor: &Actor,
) -> Result<(), CommandError> {
    if !enabled {
        return Ok(());
    }
    let app = session_app(tx, token_hash)?;
    let staff_app = matches!(app, Some(SessionApp::Console | SessionApp::Studio));
    if !(staff_app || actor.kind == UserKind::Internal) {
        return Ok(());
    }
    store::require_work(tx, token_hash, &actor.user_id, work_action(app))
}

/// Whether the account that first sent a reviewed Studio replay may still be its origin.
/// While enforcement is off, this is always yes, as before F01-07. With it on, the
/// account needs an active `studio.work` grant, the same grant a Studio session needs.
pub fn replay_origin_allowed_if(
    enabled: bool,
    tx: &Tx<'_>,
    account_id: &str,
) -> Result<bool, CommandError> {
    if !enabled {
        return Ok(true);
    }
    Ok(store::decide_grant(tx, account_id, Action::StudioWork)? == policy::Decision::Allow)
}

/// The app recorded on the session. Sessions from before apps were recorded have none.
fn session_app(tx: &Tx<'_>, token_hash: &str) -> Result<Option<SessionApp>, CommandError> {
    let row = tx
        .query_opt(
            "SELECT application FROM accounts.sessions WHERE token_hash = $1",
            &[&token_hash],
        )?
        .ok_or_else(CommandError::signed_out)?;
    row.try_get::<_, Option<String>>(0)?
        .map(|name| SessionApp::from_name(&name).ok_or_else(CommandError::signed_out))
        .transpose()
}

pub fn valid_reference(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn references<const N: usize>(values: [&str; N]) -> bool {
    values.into_iter().all(valid_reference)
}

/// Operator commands. Each runs in its own transaction and returns false for a
/// refusal, which changes nothing.
pub async fn grant_platform(
    pool: &Pool,
    account: String,
    permission: String,
    reviewer: String,
    case_ref: String,
) -> Result<bool, CommandError> {
    if !references([&account, &reviewer, &case_ref]) {
        return Ok(false);
    }
    run(pool, move |tx| {
        store::grant_platform(tx, &account, &permission, &reviewer, &case_ref)
    })
    .await
}

pub async fn revoke_platform(
    pool: &Pool,
    account: String,
    permission: String,
    reviewer: String,
    case_ref: String,
) -> Result<bool, CommandError> {
    if !references([&account, &reviewer, &case_ref]) {
        return Ok(false);
    }
    run(pool, move |tx| {
        store::revoke_platform(tx, &account, &permission, &reviewer, &case_ref)
    })
    .await
}

pub async fn open_recovery(
    pool: &Pool,
    account: String,
    officer: String,
    case_ref: String,
) -> Result<bool, CommandError> {
    if !references([&account, &officer, &case_ref]) {
        return Ok(false);
    }
    run(pool, move |tx| {
        store::open_recovery(tx, &account, &officer, &case_ref)
    })
    .await
}

pub async fn record_owner_verification(
    pool: &Pool,
    account: String,
    case_ref: String,
    verifier: String,
    passed: bool,
) -> Result<store::Verification, CommandError> {
    if !references([&account, &verifier, &case_ref]) {
        return Ok(store::Verification::Refused);
    }
    run(pool, move |tx| {
        store::record_owner_verification(tx, &account, &case_ref, &verifier, passed)
    })
    .await
}
