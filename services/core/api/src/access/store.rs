//! Facts and transitions behind the F01-07 access decisions, read and written
//! inside the caller's transaction. Rows lock for the whole transaction, so a
//! recovery step and an access decision cannot interleave.

use std::time::SystemTime;

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Tx, error::CommandError};

use super::policy::{
    AccessState, Account, Action, Authentication, Decision, Factor, Phase, RecoveryEvent, Request,
    Resource, SessionFacts, authorize, authorize_grant, recovery_step, valid_id,
};

/// A credential the identity provider reports for an account. A missing
/// `device_ref` means the adapter could not attest the authenticator.
#[derive(Clone, Debug)]
pub struct ProviderFactor {
    pub provider_ref: String,
    pub device_ref: Option<String>,
}

#[derive(Clone, Copy)]
enum Lock {
    Share,
    Update,
}

impl Lock {
    const fn clause(self) -> &'static str {
        match self {
            Self::Share => "FOR SHARE",
            Self::Update => "FOR UPDATE",
        }
    }
}

fn user_ref(tx: &Tx<'_>, account_id: &str) -> Result<Option<String>, CommandError> {
    Ok(tx
        .query_opt(
            "SELECT id::text FROM identity.user_refs WHERE legacy_user_id = $1",
            &[&account_id],
        )?
        .map(|row| row.try_get::<_, String>(0))
        .transpose()?)
}

fn load_state(
    tx: &Tx<'_>,
    user_ref: &str,
    account_id: &str,
    lock: Lock,
) -> Result<Option<AccessState>, CommandError> {
    let sql = format!(
        "SELECT generation, phase, case_ref, case_generation FROM identity.access_state
         WHERE user_id = $1::text::uuid {}",
        lock.clause()
    );
    tx.query_opt(&sql, &[&user_ref])?
        .map(|row| -> Result<AccessState, CommandError> {
            let phase: String = row.try_get(1)?;
            Ok(AccessState {
                user: account_id.to_owned(),
                generation: row.try_get(0)?,
                phase: Phase::parse(&phase).ok_or_else(CommandError::signed_out)?,
                case_ref: row.try_get(2)?,
                case_generation: row.try_get(3)?,
            })
        })
        .transpose()
}

fn ensure_state(tx: &Tx<'_>, user_ref: &str) -> Result<(), CommandError> {
    tx.execute(
        "INSERT INTO identity.access_state (user_id) VALUES ($1::text::uuid)
         ON CONFLICT (user_id) DO NOTHING",
        &[&user_ref],
    )?;
    Ok(())
}

fn save_state(tx: &Tx<'_>, user_ref: &str, state: &AccessState) -> Result<(), CommandError> {
    tx.execute(
        "UPDATE identity.access_state
         SET generation = $2, phase = $3, case_ref = $4, case_generation = $5
         WHERE user_id = $1::text::uuid",
        &[
            &user_ref,
            &state.generation,
            &state.phase.name(),
            &state.case_ref,
            &state.case_generation,
        ],
    )?;
    Ok(())
}

struct Event<'a> {
    actor: &'a str,
    action: &'a str,
    target_type: &'a str,
    account_id: &'a str,
    case_ref: &'a str,
    reason: &'a str,
}

fn audit(tx: &Tx<'_>, event: &Event<'_>, allowed: bool) -> Result<(), CommandError> {
    tx.execute(
        "INSERT INTO audit.audit_logs (actor_id, action, target_type, target_ref, reason, outcome)
         VALUES ($1, $2, $3,
                 jsonb_build_object('user_id', $4::text, 'case_ref', $5::text), $6, $7)",
        &[
            &event.actor,
            &event.action,
            &event.target_type,
            &event.account_id,
            &event.case_ref,
            &event.reason,
            &if allowed { "succeeded" } else { "denied" },
        ],
    )?;
    Ok(())
}

/// Records the generation a new application session was issued under. It also copies
/// the provider's confirmation for this login, if the adapter recorded one under the
/// same generation. Without it the session carries no passkey proof.
pub fn bind_session(
    tx: &Tx<'_>,
    token_hash: &str,
    account_id: &str,
    authenticated_at: SystemTime,
) -> Result<(), CommandError> {
    let user_ref = user_ref(tx, account_id)?.ok_or_else(CommandError::signed_out)?;
    ensure_state(tx, &user_ref)?;
    let state =
        load_state(tx, &user_ref, account_id, Lock::Share)?.ok_or_else(CommandError::signed_out)?;
    tx.execute(
        "INSERT INTO identity.session_proofs
             (token_hash, user_id, generation, case_ref, user_verified, factor_ref)
         SELECT $1::text, $2::text::uuid, $3::bigint, $4::text,
                coalesce(e.user_verified, false), e.credential_ref
         FROM (SELECT 1) one
         LEFT JOIN accounts.users u ON u.id = $5
         LEFT JOIN identity.login_evidence e
           ON e.issuer = u.oidc_issuer AND e.subject = u.oidc_subject
          AND e.auth_time = $6::timestamptz AND e.generation = $3::bigint
         WHERE true
         ON CONFLICT (token_hash) DO NOTHING",
        &[
            &token_hash,
            &user_ref,
            &state.generation,
            &state.case_ref,
            &account_id,
            &authenticated_at,
        ],
    )?;
    Ok(())
}

/// The account a linked identity belongs to, if any.
pub fn account_for_identity(
    tx: &Tx<'_>,
    issuer: &str,
    subject: &str,
) -> Result<Option<String>, CommandError> {
    Ok(tx
        .query_opt(
            "SELECT id FROM accounts.users WHERE oidc_issuer = $1 AND oidc_subject = $2
                AND NOT disabled",
            &[&issuer, &subject],
        )?
        .map(|row| row.try_get::<_, String>(0))
        .transpose()?)
}

/// Stores what the provider confirmed for one login: which credential signed in and
/// whether the provider verified the user (PIN or biometric).
pub fn record_login_evidence(
    tx: &Tx<'_>,
    account_id: &str,
    issuer: &str,
    subject: &str,
    authenticated_at: SystemTime,
    credential_ref: &str,
    user_verified: bool,
) -> Result<bool, CommandError> {
    if !valid_id(credential_ref) {
        return Ok(false);
    }
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(false);
    };
    ensure_state(tx, &user_ref)?;
    let Some(state) = load_state(tx, &user_ref, account_id, Lock::Share)? else {
        return Ok(false);
    };
    tx.execute(
        "DELETE FROM identity.login_evidence WHERE recorded_at < now() - interval '1 day'",
        &[],
    )?;
    Ok(tx.execute(
        "INSERT INTO identity.login_evidence
             (issuer, subject, auth_time, generation, credential_ref, user_verified)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (issuer, subject, auth_time) DO NOTHING",
        &[
            &issuer,
            &subject,
            &authenticated_at,
            &state.generation,
            &credential_ref,
            &user_verified,
        ],
    )? == 1)
}

/// Reconciles the local inventory with what the provider lists now. Credentials the
/// provider no longer lists are revoked. New ones count only with an attested device
/// and only while the account may enroll.
pub fn sync_factors(
    tx: &Tx<'_>,
    account_id: &str,
    provider: &[ProviderFactor],
) -> Result<AccessState, CommandError> {
    let user_ref = user_ref(tx, account_id)?.ok_or_else(CommandError::forbidden)?;
    ensure_state(tx, &user_ref)?;
    let mut state =
        load_state(tx, &user_ref, account_id, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    let listed: Vec<&str> = provider
        .iter()
        .map(|factor| factor.provider_ref.as_str())
        .collect();
    tx.execute(
        "UPDATE identity.mfa_factors SET revoked_at = clock_timestamp()
         WHERE user_id = $1::text::uuid AND revoked_at IS NULL AND NOT (provider_ref = ANY($2))",
        &[&user_ref, &listed],
    )?;
    if matches!(state.phase, Phase::Active | Phase::Enroll) {
        for factor in provider {
            let Some(device) = factor.device_ref.as_deref() else {
                continue;
            };
            if !valid_id(&factor.provider_ref) || !valid_id(device) {
                continue;
            }
            tx.execute(
                "INSERT INTO identity.mfa_factors (user_id, provider_ref, device_ref, generation, case_ref)
                 VALUES ($1::text::uuid, $2, $3, $4, $5)
                 ON CONFLICT (user_id, provider_ref) DO UPDATE SET revoked_at = NULL
                 WHERE identity.mfa_factors.revoked_at IS NOT NULL
                   AND identity.mfa_factors.generation = EXCLUDED.generation
                   AND identity.mfa_factors.case_ref IS NOT DISTINCT FROM EXCLUDED.case_ref",
                &[
                    &user_ref,
                    &factor.provider_ref,
                    &device,
                    &state.generation,
                    &state.case_ref,
                ],
            )?;
        }
    }
    if state.phase == Phase::Enroll && has_separate_pair(tx, &user_ref, &state)? {
        let case_ref = state.case_ref.clone().unwrap_or_default();
        let next = recovery_step(
            &state,
            RecoveryEvent::SeparatePasskeysEnrolled,
            account_id,
            Some(&case_ref),
            state.case_generation,
        );
        if next != state {
            save_state(tx, &user_ref, &next)?;
            tx.execute(
                "UPDATE identity.recovery_cases SET enrolled_at = clock_timestamp(),
                        closed_at = clock_timestamp()
                 WHERE case_ref = $1 AND user_id = $2::text::uuid",
                &[&case_ref, &user_ref],
            )?;
            audit(
                tx,
                &Event {
                    actor: "system",
                    action: "complete",
                    target_type: "recovery_case",
                    account_id,
                    case_ref: &case_ref,
                    reason: "separate_passkeys_enrolled",
                },
                true,
            )?;
            state = next;
        }
    }
    Ok(state)
}

fn has_separate_pair(
    tx: &Tx<'_>,
    user_ref: &str,
    state: &AccessState,
) -> Result<bool, CommandError> {
    Ok(tx
        .query_one(
            "SELECT EXISTS (
                 SELECT FROM identity.mfa_factors a JOIN identity.mfa_factors b
                   ON b.user_id = a.user_id AND b.id <> a.id
                  AND b.provider_ref <> a.provider_ref AND b.device_ref <> a.device_ref
                 WHERE a.user_id = $1::text::uuid AND a.revoked_at IS NULL AND b.revoked_at IS NULL
                   AND a.generation = $2 AND b.generation = $2
                   AND a.case_ref IS NOT DISTINCT FROM $3 AND b.case_ref IS NOT DISTINCT FROM $3)",
            &[&user_ref, &state.generation, &state.case_ref],
        )?
        .try_get(0)?)
}

/// The account, its access state and its active platform grants, locked for the
/// transaction. `None` is an account without a linked identity row or access state.
fn load_account(
    tx: &Tx<'_>,
    account_id: &str,
) -> Result<Option<(String, AccessState, Account)>, CommandError> {
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(None);
    };
    let Some(account) = tx.query_opt(
        "SELECT verified AND NOT disabled, oidc_issuer IS NOT NULL AND oidc_subject IS NOT NULL
         FROM accounts.users WHERE id = $1 FOR SHARE",
        &[&account_id],
    )?
    else {
        return Ok(None);
    };
    let Some(state) = load_state(tx, &user_ref, account_id, Lock::Share)? else {
        return Ok(None);
    };
    let internal = tx
        .query(
            "SELECT permission FROM identity.platform_grants
             WHERE user_id = $1::text::uuid AND revoked_at IS NULL FOR SHARE",
            &[&user_ref],
        )?
        .iter()
        .map(|row| row.try_get::<_, String>(0))
        .collect::<Result<Vec<_>, _>>()?;
    let account = Account {
        id: account_id.to_owned(),
        linked: account.try_get(1)?,
        enabled: account.try_get(0)?,
        internal,
        ..Account::default()
    };
    Ok(Some((user_ref, state, account)))
}

/// The grant decision for an account with no live session, such as the account behind a
/// reviewed Studio replay. It shares `load_account` and the policy with `decide_work`.
pub fn decide_grant(
    tx: &Tx<'_>,
    account_id: &str,
    action: Action,
) -> Result<Decision, CommandError> {
    Ok(match load_account(tx, account_id)? {
        Some((_, state, account)) => authorize_grant(&account, &state, action),
        None => Decision::DenyIdentity,
    })
}

/// The decision for staff work in Console or Studio, with every fact loaded now.
pub fn decide_work(
    tx: &Tx<'_>,
    token_hash: &str,
    account_id: &str,
    action: Action,
) -> Result<Decision, CommandError> {
    let Some((user_ref, state, account)) = load_account(tx, account_id)? else {
        return Ok(Decision::DenyIdentity);
    };
    let session = match tx.query_opt(
        "SELECT generation, case_ref, user_verified, factor_ref, user_id = $2::text::uuid
         FROM identity.session_proofs WHERE token_hash = $1",
        &[&token_hash, &user_ref],
    )? {
        Some(row) => SessionFacts {
            valid: true,
            user: if row.try_get::<_, bool>(4)? {
                account_id.to_owned()
            } else {
                String::new()
            },
            generation: row.try_get(0)?,
            case_ref: row.try_get(1)?,
            user_verified: row.try_get(2)?,
            factor: row.try_get(3)?,
        },
        None => SessionFacts {
            valid: true,
            user: account_id.to_owned(),
            generation: 0,
            case_ref: None,
            user_verified: false,
            factor: None,
        },
    };
    let factors = tx
        .query(
            "SELECT provider_ref, device_ref, generation, case_ref FROM identity.mfa_factors
             WHERE user_id = $1::text::uuid AND revoked_at IS NULL FOR SHARE",
            &[&user_ref],
        )?
        .iter()
        .map(|row| -> Result<Factor, postgres::Error> {
            Ok(Factor {
                id: row.try_get(0)?,
                device: row.try_get(1)?,
                user: account_id.to_owned(),
                generation: row.try_get(2)?,
                case_ref: row.try_get(3)?,
                active: true,
            })
        })
        .collect::<Result<Vec<_>, postgres::Error>>()?;
    Ok(authorize(&Request {
        account: &account,
        selected_organizer: None,
        resource: &Resource::default(),
        action: Some(action),
        state: &state,
        auth: &Authentication { session, factors },
    }))
}

/// Maps a denial to the response legacy clients already understand.
pub fn require_work(
    tx: &Tx<'_>,
    token_hash: &str,
    account_id: &str,
    action: Action,
) -> Result<(), CommandError> {
    match decide_work(tx, token_hash, account_id, action)? {
        Decision::Allow => Ok(()),
        Decision::DenyIdentity => Err(CommandError::signed_out()),
        Decision::DenyScope | Decision::DenyMfa => Err(CommandError::forbidden()),
    }
}

/// Grants a platform work permission to an internal account after a reviewed
/// assignment. The reviewer cannot grant their own account.
pub fn grant_platform(
    tx: &Tx<'_>,
    account_id: &str,
    permission: &str,
    reviewer: &str,
    case_ref: &str,
) -> Result<bool, CommandError> {
    if reviewer == account_id
        || !matches!(
            permission,
            "console.work"
                | "studio.work"
                | "organizers.verification.review"
                | "organizers.verification.assign"
        )
    {
        return Ok(false);
    }
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(false);
    };
    Audit::new(reviewer, SystemClock.now_unix_ms()).set_context(tx, "platform_grant")?;
    let eligible = tx.query_opt(
        "SELECT 1 FROM accounts.users WHERE id = $1 AND kind = 'internal' AND verified
            AND NOT disabled FOR SHARE",
        &[&account_id],
    )?;
    if eligible.is_none() {
        return Ok(false);
    }
    let inserted = tx.execute(
        "INSERT INTO identity.platform_grants (user_id, permission, case_ref, granted_by)
         VALUES ($1::text::uuid, $2, $3, $4)
         ON CONFLICT (user_id, permission) WHERE revoked_at IS NULL DO NOTHING",
        &[&user_ref, &permission, &case_ref, &reviewer],
    )?;
    audit(
        tx,
        &Event {
            actor: reviewer,
            action: "grant",
            target_type: "platform_grant",
            account_id,
            case_ref,
            reason: permission,
        },
        true,
    )?;
    Ok(inserted == 1)
}

pub fn revoke_platform(
    tx: &Tx<'_>,
    account_id: &str,
    permission: &str,
    reviewer: &str,
    case_ref: &str,
) -> Result<bool, CommandError> {
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(false);
    };
    Audit::new(reviewer, SystemClock.now_unix_ms()).set_context(tx, "platform_grant")?;
    let revoked = tx.execute(
        "UPDATE identity.platform_grants SET revoked_at = clock_timestamp(), revoked_by = $3
         WHERE user_id = $1::text::uuid AND permission = $2 AND revoked_at IS NULL",
        &[&user_ref, &permission, &reviewer],
    )?;
    if revoked == 1 {
        audit(
            tx,
            &Event {
                actor: reviewer,
                action: "revoke",
                target_type: "platform_grant",
                account_id,
                case_ref,
                reason: permission,
            },
            true,
        )?;
    }
    Ok(revoked == 1)
}

/// An officer opens a recovery case for an account that lost every factor. Access
/// that requires MFA stops at once. Nothing is revoked until the owner is verified.
pub fn open_recovery(
    tx: &Tx<'_>,
    account_id: &str,
    officer: &str,
    case_ref: &str,
) -> Result<bool, CommandError> {
    if officer == account_id {
        return Ok(false);
    }
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(false);
    };
    let linked = tx.query_opt(
        "SELECT 1 FROM accounts.users WHERE id = $1 AND NOT disabled
            AND oidc_issuer IS NOT NULL FOR SHARE",
        &[&account_id],
    )?;
    if linked.is_none() {
        return Ok(false);
    }
    ensure_state(tx, &user_ref)?;
    let state =
        load_state(tx, &user_ref, account_id, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    let next = recovery_step(
        &state,
        RecoveryEvent::AuthorizeRecovery,
        account_id,
        Some(case_ref),
        state.generation.checked_add(1),
    );
    let Some(generation) = next.case_generation.filter(|_| next != state) else {
        return Ok(false);
    };
    Audit::new(officer, SystemClock.now_unix_ms()).set_context(tx, "owner_recovery")?;
    let inserted = tx.execute(
        "INSERT INTO identity.recovery_cases (case_ref, user_id, generation, opened_by)
         VALUES ($1, $2::text::uuid, $3, $4) ON CONFLICT (case_ref) DO NOTHING",
        &[&case_ref, &user_ref, &generation, &officer],
    )?;
    if inserted != 1 {
        return Ok(false);
    }
    save_state(tx, &user_ref, &next)?;
    audit(
        tx,
        &Event {
            actor: officer,
            action: "open",
            target_type: "recovery_case",
            account_id,
            case_ref,
            reason: "owner_recovery",
        },
        true,
    )?;
    Ok(true)
}

/// Records the second officer's owner verification. A failure keeps the case where
/// it is. Success advances the generation, so earlier sessions and credentials stop
/// counting immediately, and removes the application sessions in the same transaction.
pub fn record_owner_verification(
    tx: &Tx<'_>,
    account_id: &str,
    case_ref: &str,
    verifier: &str,
    passed: bool,
) -> Result<Verification, CommandError> {
    use Verification::{FailureRecorded, Refused, Verified};
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(Refused);
    };
    // The activity heartbeat locks its session row first and then reads the account
    // state. Taking the sessions in the same order here keeps the two from waiting on
    // each other.
    tx.query(
        "SELECT 1 FROM accounts.sessions WHERE user_id = $1 ORDER BY token_hash FOR UPDATE",
        &[&account_id],
    )?;
    let Some(state) = load_state(tx, &user_ref, account_id, Lock::Update)? else {
        return Ok(Refused);
    };
    let case = tx.query_opt(
        "SELECT generation, opened_by FROM identity.recovery_cases
         WHERE case_ref = $1 AND user_id = $2::text::uuid AND closed_at IS NULL FOR UPDATE",
        &[&case_ref, &user_ref],
    )?;
    let Some(case) = case else {
        return Ok(Refused);
    };
    let (generation, opened_by): (i64, String) = (case.try_get(0)?, case.try_get(1)?);
    if state.phase != Phase::VerifyOwner
        || state.case_ref.as_deref() != Some(case_ref)
        || state.case_generation != Some(generation)
        || verifier == opened_by
        || verifier == account_id
    {
        return Ok(Refused);
    }
    Audit::new(verifier, SystemClock.now_unix_ms()).set_context(tx, "owner_recovery")?;
    if !passed {
        tx.execute(
            "UPDATE identity.recovery_cases SET failed_verifications = failed_verifications + 1
             WHERE case_ref = $1",
            &[&case_ref],
        )?;
        audit(
            tx,
            &Event {
                actor: verifier,
                action: "verify",
                target_type: "recovery_case",
                account_id,
                case_ref,
                reason: "owner_verification_failed",
            },
            false,
        )?;
        return Ok(FailureRecorded);
    }
    let next = recovery_step(
        &state,
        RecoveryEvent::OwnerVerified,
        account_id,
        Some(case_ref),
        Some(generation),
    );
    if next == state {
        return Ok(Refused);
    }
    save_state(tx, &user_ref, &next)?;
    tx.execute(
        "UPDATE identity.recovery_cases SET owner_verified_by = $2,
                owner_verified_at = clock_timestamp(),
                app_sessions_revoked_at = clock_timestamp()
         WHERE case_ref = $1",
        &[&case_ref, &verifier],
    )?;
    tx.execute(
        "UPDATE identity.mfa_factors SET revoked_at = clock_timestamp()
         WHERE user_id = $1::text::uuid AND revoked_at IS NULL",
        &[&user_ref],
    )?;
    tx.execute(
        "DELETE FROM accounts.sessions WHERE user_id = $1",
        &[&account_id],
    )?;
    tx.execute(
        "DELETE FROM accounts.oidc_handoffs WHERE user_id = $1",
        &[&account_id],
    )?;
    tx.execute(
        "DELETE FROM accounts.links WHERE user_id = $1",
        &[&account_id],
    )?;
    audit(
        tx,
        &Event {
            actor: verifier,
            action: "verify",
            target_type: "recovery_case",
            account_id,
            case_ref,
            reason: "owner_verified",
        },
        true,
    )?;
    Ok(Verified)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verification {
    /// Owner verified. Generation advanced and application sessions are gone.
    Verified,
    /// The officer reported a failed check. The case stays closed to access.
    FailureRecorded,
    /// No matching open case, wrong phase, or the verifier is not independent.
    Refused,
}

/// What the provider adapter confirmed after it removed the account's sessions and
/// credentials and listed them again. Late or repeated confirmations are harmless.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProviderRevocation {
    pub sessions_revoked: bool,
    pub factors_revoked: bool,
}

pub fn confirm_provider_revocation(
    tx: &Tx<'_>,
    account_id: &str,
    case_ref: &str,
    confirmation: ProviderRevocation,
) -> Result<Phase, CommandError> {
    let user_ref = user_ref(tx, account_id)?.ok_or_else(CommandError::forbidden)?;
    let state =
        load_state(tx, &user_ref, account_id, Lock::Update)?.ok_or_else(CommandError::forbidden)?;
    if state.case_ref.as_deref() != Some(case_ref) || state.phase != Phase::Revoke {
        return Ok(state.phase);
    }
    tx.execute(
        "UPDATE identity.recovery_cases SET
             provider_sessions_revoked_at = CASE WHEN $2 THEN
                 coalesce(provider_sessions_revoked_at, clock_timestamp()) ELSE provider_sessions_revoked_at END,
             provider_factors_revoked_at = CASE WHEN $3 THEN
                 coalesce(provider_factors_revoked_at, clock_timestamp()) ELSE provider_factors_revoked_at END
         WHERE case_ref = $1 AND user_id = $4::text::uuid",
        &[
            &case_ref,
            &confirmation.sessions_revoked,
            &confirmation.factors_revoked,
            &user_ref,
        ],
    )?;
    let complete = tx
        .query_one(
            "SELECT app_sessions_revoked_at IS NOT NULL AND provider_sessions_revoked_at IS NOT NULL
                    AND provider_factors_revoked_at IS NOT NULL
             FROM identity.recovery_cases WHERE case_ref = $1",
            &[&case_ref],
        )?
        .try_get::<_, bool>(0)?;
    if !complete {
        return Ok(state.phase);
    }
    let next = recovery_step(
        &state,
        RecoveryEvent::SessionsAndFactorsRevoked,
        account_id,
        Some(case_ref),
        state.case_generation,
    );
    save_state(tx, &user_ref, &next)?;
    audit(
        tx,
        &Event {
            actor: "system",
            action: "revoke",
            target_type: "recovery_case",
            account_id,
            case_ref,
            reason: "provider_access_revoked",
        },
        true,
    )?;
    Ok(next.phase)
}

/// The provider identity to clean up, when the case waits for provider revocation.
pub fn revocation_target(
    tx: &Tx<'_>,
    account_id: &str,
    case_ref: &str,
) -> Result<Option<(String, String)>, CommandError> {
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(None);
    };
    let Some(state) = load_state(tx, &user_ref, account_id, Lock::Share)? else {
        return Ok(None);
    };
    if state.phase != Phase::Revoke || state.case_ref.as_deref() != Some(case_ref) {
        return Ok(None);
    }
    tx.query_opt(
        "SELECT oidc_issuer, oidc_subject FROM accounts.users
         WHERE id = $1 AND oidc_issuer IS NOT NULL AND oidc_subject IS NOT NULL",
        &[&account_id],
    )?
    .map(|row| -> Result<(String, String), postgres::Error> {
        Ok((row.try_get(0)?, row.try_get(1)?))
    })
    .transpose()
    .map_err(CommandError::from)
}

/// Where the case stands, when it is the account's current one.
pub fn case_phase(
    tx: &Tx<'_>,
    account_id: &str,
    case_ref: &str,
) -> Result<Option<Phase>, CommandError> {
    let Some(user_ref) = user_ref(tx, account_id)? else {
        return Ok(None);
    };
    Ok(load_state(tx, &user_ref, account_id, Lock::Share)?
        .filter(|state| state.case_ref.as_deref() == Some(case_ref))
        .map(|state| state.phase))
}
