//! The boundary to the identity provider. The provider owns credentials and login
//! sessions. Core owns the decision, so it accepts MFA evidence only from a trusted
//! adapter and treats a missing or unreliable answer as no evidence.

use std::{sync::Arc, time::SystemTime};

use kemxtri_postgres::{Pool, error::CommandError, run};

use super::{
    policy::Phase,
    store::{self, ProviderFactor, ProviderRevocation},
};

#[derive(Debug, Eq, PartialEq)]
pub enum ProviderError {
    Unavailable,
}

/// Claims from the validated ID token. They hint at how the user signed in. They
/// never prove user verification on their own.
#[derive(Clone, Debug, Default)]
pub struct LoginClaims {
    pub amr: Vec<String>,
    pub acr: Option<String>,
}

/// What the provider's own records say about one login.
#[derive(Clone, Debug)]
pub struct Attestation {
    pub credential_ref: String,
    pub user_verified: bool,
}

pub trait IdentityProvider: Send + Sync {
    /// The credentials the provider holds for the identity now. The list must be
    /// complete: a partial answer revokes the missing credentials locally until a full
    /// list restores them. Every adapter call needs its own timeout, because Core waits
    /// for it on the login callback.
    fn list_factors(
        &self,
        issuer: &str,
        subject: &str,
    ) -> Result<Vec<ProviderFactor>, ProviderError>;
    /// The provider's record of this login: the credential used and whether it
    /// verified the user. `None` when the provider cannot say.
    fn attest_login(
        &self,
        issuer: &str,
        subject: &str,
        authenticated_at: SystemTime,
    ) -> Result<Option<Attestation>, ProviderError>;
    fn revoke_sessions(&self, issuer: &str, subject: &str) -> Result<(), ProviderError>;
    fn remove_factors(&self, issuer: &str, subject: &str) -> Result<(), ProviderError>;
}

/// Evidence usable for MFA: the token reports a multi-factor method and the provider
/// attests user verification for a named credential. An `amr` claim alone, or an
/// attestation without the claim, is not enough.
pub fn reliable_evidence(
    claims: &LoginClaims,
    attestation: Option<Attestation>,
) -> Option<Attestation> {
    let multi_factor = claims.amr.iter().any(|method| method == "mfa");
    attestation.filter(|found| multi_factor && found.user_verified)
}

/// After the token validates, ask the provider what it knows, refresh the local
/// credential inventory and record the login evidence. Returns whether MFA evidence
/// was recorded. Any failure leaves the session without proof.
pub async fn attest_login(
    pool: &Pool,
    provider: Arc<dyn IdentityProvider>,
    issuer: String,
    subject: String,
    authenticated_at: SystemTime,
    claims: LoginClaims,
) -> Result<bool, CommandError> {
    let (provider_issuer, provider_subject) = (issuer.clone(), subject.clone());
    let answer = tokio::task::spawn_blocking(move || {
        let factors = provider.list_factors(&provider_issuer, &provider_subject)?;
        let attestation =
            provider.attest_login(&provider_issuer, &provider_subject, authenticated_at)?;
        Ok::<_, ProviderError>((factors, attestation))
    })
    .await
    .map_err(|error| CommandError::database(error.to_string()))?;
    let Ok((factors, attestation)) = answer else {
        return Ok(false);
    };
    let evidence = reliable_evidence(&claims, attestation);
    run(pool, move |tx| {
        let Some(account) = store::account_for_identity(tx, &issuer, &subject)? else {
            return Ok(false);
        };
        store::sync_factors(tx, &account, &factors)?;
        match evidence {
            Some(found) => store::record_login_evidence(
                tx,
                &account,
                &issuer,
                &subject,
                authenticated_at,
                &found.credential_ref,
                found.user_verified,
            ),
            None => Ok(false),
        }
    })
    .await
}

/// Removes the account's provider sessions and credentials for an open recovery case,
/// checks what remains, and confirms only what the check proved. Safe to repeat.
pub async fn revoke_provider_access(
    pool: &Pool,
    provider: Arc<dyn IdentityProvider>,
    account: String,
    case_ref: String,
) -> Result<Phase, CommandError> {
    let lookup = account.clone();
    let case = case_ref.clone();
    let target = run(pool, move |tx| store::revocation_target(tx, &lookup, &case)).await?;
    let Some((issuer, subject)) = target else {
        // Past this step, or not this account's case: report where it stands.
        let phase = run(pool, move |tx| store::case_phase(tx, &account, &case_ref)).await?;
        return phase.ok_or_else(CommandError::forbidden);
    };
    let confirmation = tokio::task::spawn_blocking(move || {
        let sessions = provider.revoke_sessions(&issuer, &subject).is_ok();
        let removed = provider.remove_factors(&issuer, &subject).is_ok();
        let factors = removed
            && provider
                .list_factors(&issuer, &subject)
                .is_ok_and(|left| left.is_empty());
        ProviderRevocation {
            sessions_revoked: sessions,
            factors_revoked: factors,
        }
    })
    .await
    .map_err(|error| CommandError::database(error.to_string()))?;
    run(pool, move |tx| {
        store::confirm_provider_revocation(tx, &account, &case_ref, confirmation)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims(amr: &[&str]) -> LoginClaims {
        LoginClaims {
            amr: amr.iter().map(|value| (*value).to_owned()).collect(),
            acr: None,
        }
    }

    fn attested(user_verified: bool) -> Option<Attestation> {
        Some(Attestation {
            credential_ref: "credential-1".into(),
            user_verified,
        })
    }

    #[test]
    fn evidence_needs_the_token_claim_and_the_provider_attestation() {
        assert!(reliable_evidence(&claims(&["user", "mfa"]), attested(true)).is_some());
        // The Zitadel passkey claim without verified user presence is not enough.
        assert!(reliable_evidence(&claims(&["user", "mfa"]), attested(false)).is_none());
        assert!(reliable_evidence(&claims(&["user", "mfa"]), None).is_none());
        // A password or federated login, even with an attestation, is never MFA.
        for methods in [&["pwd"][..], &["idp"], &[]] {
            assert!(reliable_evidence(&claims(methods), attested(true)).is_none());
        }
    }
}
