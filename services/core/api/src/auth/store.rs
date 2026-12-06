use std::time::SystemTime;

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use uuid::Uuid;

use super::policy::{
    LegacyAccount, OidcIdentity, OwnershipEvidence, SessionApp, VerifiedLinkProof,
    has_link_ownership,
};
use super::{digest, email, token};

pub struct IdentityLogin<'a> {
    pub identity: OidcIdentity<'a>,
    pub verified_email: Option<&'a str>,
    pub name: Option<&'a str>,
    pub authenticated_at: SystemTime,
    pub started_at: SystemTime,
}

/// Results from a server-side credential check, stored with a single-use login flow.
pub enum LinkEvidence<'a> {
    Password(&'a str),
    Google(&'a str),
    Recovery(&'a str),
}

/// Issue a short-lived code from the operator CLI after separate ownership review.
pub async fn issue_recovery(
    pool: &Pool,
    user_id: String,
    reviewer: String,
    case_ref: String,
) -> Result<Option<String>, CommandError> {
    if !valid_references([&user_id, &reviewer, &case_ref]) {
        return Ok(None);
    }
    run(pool, move |tx| {
        let owner = tx.query_opt("SELECT id FROM accounts.users WHERE id=$1 AND NOT disabled
                                 AND oidc_issuer IS NULL FOR UPDATE", &[&user_id])?;
        if owner.is_none() { return Ok(None); }
        Audit::new(&reviewer, SystemClock.now_unix_ms()).set_context(tx, "legacy_oidc_recovery")?;
        tx.execute("DELETE FROM accounts.links WHERE user_id=$1 AND purpose='oidc-recovery'", &[&user_id])?;
        let value = token();
        tx.execute("INSERT INTO accounts.links (token_hash,user_id,purpose,expires_at)
                    VALUES ($1,$2,'oidc-recovery',now()+interval '30 minutes')", &[&digest(&value), &user_id])?;
        tx.execute("INSERT INTO audit.audit_logs (actor_id,action,target_type,target_ref,reason,outcome)
                    VALUES ($1,'issue','legacy_oidc_recovery',jsonb_build_object('user_id',$2::text,'case_ref',$3::text),
                            'ownership_review','succeeded')", &[&reviewer,&user_id,&case_ref])?;
        Ok(Some(value))
    }).await
}

fn valid_references(values: [&str; 3]) -> bool {
    values.iter().all(|value| {
        !value.is_empty()
            && value.len() <= 128
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

/// Release an identity that sign-in bound to a new account, so its owner can
/// activate an earlier account instead. The new account is disabled and keeps
/// its data. The reviewer checks that account's activity before running this.
pub async fn release_identity(
    pool: &Pool,
    user_id: String,
    reviewer: String,
    case_ref: String,
) -> Result<bool, CommandError> {
    if !valid_references([&user_id, &reviewer, &case_ref]) {
        return Ok(false);
    }
    run(pool, move |tx| {
        // Only an account that sign-in created has neither earlier credential.
        // Unlinking removes both, and marks the account.
        const CREATED: &str = "SELECT oidc_issuer, oidc_subject FROM accounts.users
             WHERE id=$1 AND NOT disabled AND kind IN ('attendee','organizer')
               AND oidc_issuer IS NOT NULL AND password IS NULL AND google_subject IS NULL
               AND NOT legacy_password_recovery_required";
        let Some(row) = tx.query_opt(CREATED, &[&user_id])? else {
            return Ok(false);
        };
        let issuer: String = row.try_get(0)?;
        let subject: String = row.try_get(1)?;
        let identity = OidcIdentity {
            issuer: &issuer,
            subject: &subject,
        };
        // Same lock order as sign-in: the identity first, then the account.
        lock_identity(tx, identity)?;
        let unchanged = tx.query_opt(
            &format!("{CREATED} AND oidc_issuer=$2 AND oidc_subject=$3 FOR UPDATE"),
            &[&user_id, &issuer, &subject],
        )?;
        if unchanged.is_none() {
            return Ok(false);
        }
        Audit::new(&reviewer, SystemClock.now_unix_ms())
            .set_context(tx, "oidc_identity_release")?;
        tx.execute(
            "UPDATE accounts.users SET disabled=true, oidc_issuer=NULL, oidc_subject=NULL
             WHERE id=$1",
            &[&user_id],
        )?;
        tx.execute(
            "DELETE FROM accounts.sessions WHERE user_id=$1",
            &[&user_id],
        )?;
        tx.execute(
            "DELETE FROM accounts.oidc_handoffs WHERE user_id=$1",
            &[&user_id],
        )?;
        tx.execute("DELETE FROM accounts.links WHERE user_id=$1", &[&user_id])?;
        tx.execute(
            "INSERT INTO audit.audit_logs (actor_id,action,target_type,target_ref,reason,outcome)
             VALUES ($1,'release','oidc_identity',
                     jsonb_build_object('identity',$2::text,'user_id',$3::text,'case_ref',$4::text),
                     'ownership_review','succeeded')",
            &[&reviewer, &identity_digest(identity), &user_id, &case_ref],
        )?;
        Ok(true)
    })
    .await
}

/// Take a linked account back after a reviewed loss or misuse of its identity.
/// The account keeps its ID, data and disabled state. Every earlier way in is
/// removed. The next identity needs a recovery code, or for an internal account
/// the password from a new invitation.
pub async fn unlink_identity(
    pool: &Pool,
    user_id: String,
    reviewer: String,
    case_ref: String,
) -> Result<bool, CommandError> {
    if !valid_references([&user_id, &reviewer, &case_ref]) {
        return Ok(false);
    }
    run(pool, move |tx| {
        const LINKED: &str = "SELECT oidc_issuer, oidc_subject FROM accounts.users
             WHERE id=$1 AND oidc_issuer IS NOT NULL";
        let Some(row) = tx.query_opt(LINKED, &[&user_id])? else {
            return Ok(false);
        };
        let issuer: String = row.try_get(0)?;
        let subject: String = row.try_get(1)?;
        let identity = OidcIdentity {
            issuer: &issuer,
            subject: &subject,
        };
        // Same lock order as sign-in: the identity first, then the account.
        lock_identity(tx, identity)?;
        let unchanged = tx.query_opt(
            &format!("{LINKED} AND oidc_issuer=$2 AND oidc_subject=$3 FOR UPDATE"),
            &[&user_id, &issuer, &subject],
        )?;
        if unchanged.is_none() {
            return Ok(false);
        }
        Audit::new(&reviewer, SystemClock.now_unix_ms()).set_context(tx, "oidc_identity_unlink")?;
        // An old password or Google login may be what was stolen.
        tx.execute(
            "UPDATE accounts.users SET oidc_issuer=NULL, oidc_subject=NULL, password=NULL,
                 google_subject=NULL, google_subject_proven=false,
                 legacy_password_recovery_required=true
             WHERE id=$1",
            &[&user_id],
        )?;
        tx.execute(
            "DELETE FROM accounts.sessions WHERE user_id=$1",
            &[&user_id],
        )?;
        tx.execute(
            "DELETE FROM accounts.oidc_handoffs WHERE user_id=$1",
            &[&user_id],
        )?;
        tx.execute("DELETE FROM accounts.links WHERE user_id=$1", &[&user_id])?;
        tx.execute(
            "INSERT INTO audit.audit_logs (actor_id,action,target_type,target_ref,reason,outcome)
             VALUES ($1,'unlink','oidc_identity',
                     jsonb_build_object('identity',$2::text,'user_id',$3::text,'case_ref',$4::text),
                     'ownership_review','succeeded')",
            &[&reviewer, &identity_digest(identity), &user_id, &case_ref],
        )?;
        Ok(true)
    })
    .await
}

fn identity_digest(identity: OidcIdentity<'_>) -> String {
    let OidcIdentity { issuer, subject } = identity;
    digest(&format!("{}:{issuer}{subject}", issuer.len()))
}

/// Keeps refused links and email collisions for support. The identity is only
/// stored as a digest.
fn refuse(
    tx: &Tx<'_>,
    identity: OidcIdentity<'_>,
    app: SessionApp,
    user_id: Option<&str>,
    reason: &str,
) -> Result<Option<String>, CommandError> {
    tx.execute(
        "INSERT INTO audit.audit_logs (actor_id,action,target_type,target_ref,reason,outcome)
         VALUES ('service:oidc','link','oidc_identity',
                 jsonb_strip_nulls(jsonb_build_object(
                     'identity',$1::text,'application',$2::text,'user_id',$3::text)),
                 $4,'denied')",
        &[&identity_digest(identity), &app.as_str(), &user_id, &reason],
    )?;
    Ok(None)
}

pub fn login(
    tx: &Tx<'_>,
    login: &IdentityLogin<'_>,
    app: SessionApp,
    evidence: Option<LinkEvidence<'_>>,
) -> Result<Option<String>, CommandError> {
    let OidcIdentity { issuer, subject } = login.identity;
    if issuer.is_empty() || subject.is_empty() || issuer.len() > 512 || subject.len() > 255 {
        return Ok(None);
    }
    lock_identity(tx, login.identity)?;
    // A flow started before revocation cannot regain access through a skewed provider clock.
    let cutoff = login.authenticated_at.min(login.started_at);
    if tx
        .query_opt(
            "SELECT 1 FROM accounts.oidc_revocations
        WHERE issuer=$1 AND subject=$2 AND received_at>=$3 LIMIT 1",
            &[&issuer, &subject, &cutoff],
        )?
        .is_some()
    {
        return Ok(None);
    }

    let linked = tx.query_opt(
        "SELECT id, kind, disabled, verified FROM accounts.users
         WHERE oidc_issuer=$1 AND oidc_subject=$2 FOR UPDATE",
        &[&issuer, &subject],
    )?;
    if let Some(row) = linked {
        if evidence.is_some() {
            let id: String = row.try_get("id")?;
            return refuse(
                tx,
                login.identity,
                app,
                Some(&id),
                "identity_already_linked",
            );
        }
        if row.try_get::<_, bool>("disabled")?
            || !row.try_get::<_, bool>("verified")?
            || !app_accepts(app, row.try_get("kind")?)
        {
            return Ok(None);
        }
        return Ok(Some(row.try_get("id")?));
    }

    if let Some(evidence) = evidence {
        return link_existing(tx, login.identity, app, evidence);
    }

    let kind = match app {
        SessionApp::Main => "attendee",
        SessionApp::Organizer => "organizer",
        _ => return Ok(None),
    };
    let Some(email) = login.verified_email.and_then(email) else {
        return Ok(None);
    };
    let name: String = login
        .name
        .filter(|name| !name.trim().is_empty())
        .unwrap_or(&email)
        .trim()
        .chars()
        .take(80)
        .collect();
    let id = Uuid::now_v7().to_string();
    Audit::new(&id, SystemClock.now_unix_ms()).set_context(tx, "oidc_registration")?;
    // A conflict with a previous email routes to activation; it never selects an owner.
    let inserted = tx.execute(
        "INSERT INTO accounts.users (id, email, name, verified, kind, oidc_issuer, oidc_subject)
         VALUES ($1,$2,$3,true,$4,$5,$6) ON CONFLICT (email) DO NOTHING",
        &[&id, &email, &name, &kind, &issuer, &subject],
    )?;
    if inserted == 0 {
        return refuse(tx, login.identity, app, None, "email_in_use");
    }
    Ok(Some(id))
}

// Serialize linkage and verified revocation, including events received before the first login.
fn lock_identity(tx: &Tx<'_>, identity: OidcIdentity<'_>) -> Result<(), CommandError> {
    let OidcIdentity { issuer, subject } = identity;
    let lock = format!("kemxtri:oidc:{}:{issuer}{subject}", issuer.len());
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
        &[&lock],
    )?;
    Ok(())
}

/// Cancel a browser's pending sign-ins and end any session one already attached.
pub fn cancel_web_flows(
    tx: &Tx<'_>,
    origin: &str,
    browser_hashes: &[String],
    app: &str,
) -> Result<(), CommandError> {
    if browser_hashes.is_empty() {
        return Ok(());
    }
    // Two statements: deleting a flow waits for a callback that holds it, and
    // only a later statement sees the session that callback attached.
    let sessions = tx
        .query(
            "DELETE FROM accounts.oidc_flows
             WHERE origin=$1 AND native_redirect IS NULL AND browser_hash=ANY($2)
             RETURNING web_session_hash",
            &[&origin, &browser_hashes],
        )?
        .iter()
        .map(|row| row.try_get::<_, Option<String>>(0))
        .collect::<Result<Vec<_>, _>>()?;
    let sessions: Vec<String> = sessions.into_iter().flatten().collect();
    if !sessions.is_empty() {
        tx.execute(
            "DELETE FROM accounts.sessions WHERE token_hash=ANY($1) AND application=$2",
            &[&sessions, &app],
        )?;
    }
    Ok(())
}

/// Apply a reset or revocation reported by the authenticated identity adapter.
pub(super) fn revoke_identity(
    tx: &Tx<'_>,
    identity: OidcIdentity<'_>,
    event_id: &str,
) -> Result<(), CommandError> {
    lock_identity(tx, identity)?;
    let OidcIdentity { issuer, subject } = identity;
    let inserted = tx.execute(
        "INSERT INTO accounts.oidc_revocations (issuer, subject, event_hash)
        VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        &[&issuer, &subject, &digest(event_id)],
    )?;
    if inserted == 0 {
        return Ok(());
    }
    let target = tx.query_opt(
        "SELECT id FROM accounts.users WHERE oidc_issuer=$1 AND oidc_subject=$2 FOR UPDATE",
        &[&issuer, &subject],
    )?;
    if let Some(target) = target {
        let id: String = target.try_get(0)?;
        Audit::new("service:oidc-revocation", SystemClock.now_unix_ms())
            .set_context(tx, "oidc_provider_revocation")?;
        tx.execute("DELETE FROM accounts.sessions WHERE user_id=$1", &[&id])?;
        tx.execute(
            "DELETE FROM accounts.oidc_handoffs WHERE user_id=$1",
            &[&id],
        )?;
        tx.execute("INSERT INTO audit.audit_logs (actor_id,action,target_type,target_ref,reason,outcome)
                     VALUES ('service:oidc-revocation','revoke','account',jsonb_build_object('user_id',$1::text),
                             'oidc_provider_revocation','succeeded')", &[&id])?;
    }
    Ok(())
}

/// A buyer (`attendee`) may open Organizer to start an application, and an
/// organizer account may buy in Main: one account holds both roles.
fn app_accepts(app: SessionApp, kind: &str) -> bool {
    match app {
        SessionApp::Main => true,
        SessionApp::Organizer => {
            matches!(
                kind,
                "organizer" | "organizerStaff" | "attendee" | "internal"
            )
        }
        SessionApp::Team => matches!(kind, "organizer" | "organizerStaff" | "internal"),
        SessionApp::Console | SessionApp::Studio => kind == "internal",
    }
}

fn link_existing(
    tx: &Tx<'_>,
    identity: OidcIdentity<'_>,
    app: SessionApp,
    evidence: LinkEvidence<'_>,
) -> Result<Option<String>, CommandError> {
    let fields = "SELECT u.id,u.kind,u.disabled,u.verified,u.google_subject,u.google_subject_proven,u.oidc_issuer,
                  (u.password IS NOT NULL AND NOT u.legacy_password_recovery_required) AS eligible_password
                  FROM accounts.users u";
    let (row, evidence) = match evidence {
        LinkEvidence::Password(id) => (
            tx.query_opt(&format!("{fields} WHERE u.id=$1 FOR UPDATE OF u"), &[&id])?,
            OwnershipEvidence::LegacyPassword,
        ),
        LinkEvidence::Google(subject) => (
            tx.query_opt(
                &format!("{fields} WHERE u.google_subject=$1 FOR UPDATE OF u"),
                &[&subject],
            )?,
            OwnershipEvidence::GoogleSubject(subject),
        ),
        LinkEvidence::Recovery(hash) => (
            tx.query_opt(
                &format!(
                    "{fields} JOIN accounts.links l ON l.user_id=u.id
                          WHERE l.token_hash=$1 AND l.purpose='oidc-recovery' AND l.expires_at>now()
                          FOR UPDATE OF u, l"
                ),
                &[&hash],
            )?,
            OwnershipEvidence::ReviewedRecovery,
        ),
    };
    let Some(row) = row else {
        return refuse(tx, identity, app, None, "no_matching_account");
    };
    let id: String = row.try_get("id")?;
    if !app_accepts(app, row.try_get("kind")?)
        || row.try_get::<_, Option<String>>("oidc_issuer")?.is_some()
    {
        return refuse(tx, identity, app, Some(&id), "account_not_eligible");
    }
    let account = LegacyAccount {
        id: &id,
        disabled: row.try_get("disabled")?,
        verified: row.try_get("verified")?,
        google_subject: row.try_get("google_subject")?,
        google_subject_proven: row.try_get("google_subject_proven")?,
        has_password: row.try_get("eligible_password")?,
    };
    let proof = VerifiedLinkProof {
        legacy_id: &id,
        identity,
        evidence,
    };
    if !has_link_ownership(&account, identity, Some(&proof)) {
        return refuse(tx, identity, app, Some(&id), "ownership_not_proven");
    }

    Audit::new(&id, SystemClock.now_unix_ms()).set_context(tx, "legacy_oidc_link")?;
    tx.execute(
        "UPDATE accounts.users SET oidc_issuer=$2,oidc_subject=$3,verified=true WHERE id=$1",
        &[&id, &identity.issuer, &identity.subject],
    )?;
    tx.execute("DELETE FROM accounts.sessions WHERE user_id=$1", &[&id])?;
    tx.execute("DELETE FROM accounts.links WHERE user_id=$1", &[&id])?;
    Ok(Some(id))
}

pub fn create_session(
    tx: &Tx<'_>,
    user_id: &str,
    app: SessionApp,
    authenticated_at: SystemTime,
) -> Result<String, CommandError> {
    let now: SystemTime = tx.query_one("SELECT clock_timestamp()", &[])?.try_get(0)?;
    let authenticated_at = authenticated_at.min(now);
    let expires_at = authenticated_at + app.profile().absolute_lifetime;
    if expires_at <= now {
        return Err(CommandError::signed_out());
    }
    let value = token();
    tx.execute(
        "INSERT INTO accounts.sessions (token_hash,user_id,expires_at,application,authenticated_at,last_activity_at)
         VALUES ($1,$2,$3,$4,$5,$6)",
        &[&digest(&value), &user_id, &expires_at, &app.as_str(), &authenticated_at, &now],
    )?;
    crate::access::store::bind_session(tx, &digest(&value), user_id, authenticated_at)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_account_can_buy_and_open_organizer_but_staff_apps_stay_closed() {
        for kind in ["attendee", "organizer", "organizerStaff"] {
            assert!(app_accepts(SessionApp::Main, kind), "{kind} in Main");
            assert!(
                app_accepts(SessionApp::Organizer, kind),
                "{kind} in Organizer"
            );
        }
        assert!(!app_accepts(SessionApp::Team, "attendee"));
        for app in [SessionApp::Console, SessionApp::Studio] {
            for kind in ["attendee", "organizer", "organizerStaff"] {
                assert!(!app_accepts(app, kind), "{kind} in {app:?}");
            }
            assert!(app_accepts(app, "internal"));
        }
        assert!(!app_accepts(SessionApp::Organizer, "unknown"));
    }
}
