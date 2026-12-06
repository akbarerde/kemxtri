//! Effective permissions, passkey evidence and owner recovery against PostgreSQL,
//! with a fake identity provider. Synthetic data only.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

use kemxtri_api::{
    access::{
        self,
        policy::{Action, Decision, Phase},
        provider::{
            Attestation, IdentityProvider, LoginClaims, ProviderError, attest_login,
            revoke_provider_access,
        },
        store::{self, ProviderFactor, Verification},
    },
    auth::{self, policy::SessionApp, store as sessions},
    rpc::{Actor, Role, UserKind},
    services,
};
use kemxtri_postgres::{Pool, SYSTEM_MIGRATIONS, Tx, error::CommandError, migrate, run};

const ISSUER: &str = "https://identity.example.test";

#[derive(Default)]
struct FakeProvider {
    factors: Mutex<Vec<ProviderFactor>>,
    attestation: Mutex<Option<Attestation>>,
    remove_fails: AtomicBool,
    sessions_fail: AtomicBool,
    down: AtomicBool,
}

impl FakeProvider {
    fn with(factors: &[(&str, &str)]) -> Arc<Self> {
        let provider = Self::default();
        *provider.factors.lock().unwrap() = factors
            .iter()
            .map(|(id, device)| factor(id, device))
            .collect();
        Arc::new(provider)
    }
}

impl IdentityProvider for FakeProvider {
    fn list_factors(&self, _: &str, _: &str) -> Result<Vec<ProviderFactor>, ProviderError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(ProviderError::Unavailable);
        }
        Ok(self.factors.lock().unwrap().clone())
    }
    fn attest_login(
        &self,
        _: &str,
        _: &str,
        _: SystemTime,
    ) -> Result<Option<Attestation>, ProviderError> {
        if self.down.load(Ordering::SeqCst) {
            return Err(ProviderError::Unavailable);
        }
        Ok(self.attestation.lock().unwrap().clone())
    }
    fn revoke_sessions(&self, _: &str, _: &str) -> Result<(), ProviderError> {
        if self.sessions_fail.load(Ordering::SeqCst) {
            Err(ProviderError::Unavailable)
        } else {
            Ok(())
        }
    }
    fn remove_factors(&self, _: &str, _: &str) -> Result<(), ProviderError> {
        if self.remove_fails.load(Ordering::SeqCst) {
            return Err(ProviderError::Unavailable);
        }
        self.factors.lock().unwrap().clear();
        Ok(())
    }
}

fn factor(id: &str, device: &str) -> ProviderFactor {
    ProviderFactor {
        provider_ref: id.into(),
        device_ref: Some(device.into()),
    }
}

fn add_user(tx: &Tx<'_>, id: &str, kind: &str, role: Option<&str>, subject: Option<&str>) {
    let email = format!("{id}@example.test");
    let issuer = subject.map(|_| ISSUER);
    tx.execute(
        "INSERT INTO accounts.users (id,email,name,verified,kind,role,oidc_issuer,oidc_subject)
         VALUES ($1,$2,'Synthetic person',true,$3,$4,$5,$6)",
        &[&id, &email, &kind, &role, &issuer, &subject],
    )
    .unwrap();
}

/// A login that finished `age` seconds ago, with the provider's evidence when given.
fn sign_in(
    tx: &Tx<'_>,
    id: &str,
    subject: &str,
    age: u64,
    evidence: Option<(&str, bool)>,
) -> String {
    sign_in_app(tx, id, subject, age, evidence, SessionApp::Console)
}

fn sign_in_app(
    tx: &Tx<'_>,
    id: &str,
    subject: &str,
    age: u64,
    evidence: Option<(&str, bool)>,
    app: SessionApp,
) -> String {
    let at = SystemTime::now() - Duration::from_secs(age);
    if let Some((credential, verified)) = evidence {
        assert!(
            store::record_login_evidence(tx, id, ISSUER, subject, at, credential, verified)
                .unwrap()
        );
    }
    sessions::create_session(tx, id, app, at).unwrap()
}

fn decide(tx: &Tx<'_>, token: &str, id: &str, action: Action) -> Decision {
    store::decide_work(tx, &auth::digest(token), id, action).unwrap()
}

fn staff_actor(id: &str, kind: UserKind) -> Actor {
    Actor {
        user_id: id.into(),
        kind,
        role: Some(Role::Staff),
        device_id: None,
        name: "Synthetic person".into(),
        email: format!("{id}@example.test"),
    }
}

/// Dropping the last pool handle closes blocking connections, off the async workers.
async fn close(pool: Pool) {
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

async fn connect() -> Pool {
    tokio::task::spawn_blocking(|| {
        let pool = Pool::connect(&std::env::var("KEMXTRI_F01_07_DATABASE_URL").unwrap()).unwrap();
        let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
        modules.extend(services::migrations());
        migrate(&pool, &modules).unwrap();
        pool
    })
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_07_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn staff_work_needs_a_grant_a_linked_account_and_passkey_proof() {
    let pool = connect().await;
    run(&pool, |tx| {
        add_user(
            tx,
            "staff-1",
            "internal",
            Some("staff"),
            Some("sub-staff-1"),
        );
        add_user(tx, "solo-1", "internal", Some("staff"), Some("sub-solo-1"));
        add_user(tx, "twin-1", "internal", Some("staff"), Some("sub-twin-1"));
        add_user(tx, "legacy-owner", "internal", Some("owner"), None);
        add_user(tx, "buyer-1", "attendee", None, Some("sub-buyer-1"));
        add_user(
            tx,
            "officer-a",
            "internal",
            Some("owner"),
            Some("sub-officer-a"),
        );

        // Role owner on a legacy account that was never linked is not an identity.
        let legacy = sign_in(tx, "legacy-owner", "none", 90, None);
        assert_eq!(
            decide(tx, &legacy, "legacy-owner", Action::ConsoleWork),
            Decision::DenyIdentity
        );

        // A linked staff account has no grant yet, whatever its legacy role says.
        let plain = sign_in(tx, "staff-1", "sub-staff-1", 80, None);
        assert_eq!(
            decide(tx, &plain, "staff-1", Action::ConsoleWork),
            Decision::DenyScope
        );

        // Grants are reviewed: no self-grant, only internal accounts, only known permissions.
        assert!(
            !store::grant_platform(tx, "staff-1", "console.work", "staff-1", "grant-0").unwrap()
        );
        assert!(
            !store::grant_platform(tx, "buyer-1", "console.work", "officer-a", "grant-0").unwrap()
        );
        assert!(
            !store::grant_platform(tx, "staff-1", "owner.everything", "officer-a", "grant-0")
                .unwrap()
        );
        for user in ["staff-1", "solo-1", "twin-1"] {
            assert!(
                store::grant_platform(tx, user, "console.work", "officer-a", "grant-1").unwrap()
            );
        }
        assert!(
            !store::grant_platform(tx, "staff-1", "console.work", "officer-a", "grant-1").unwrap()
        );
        assert_eq!(
            decide(tx, &plain, "staff-1", Action::ConsoleWork),
            Decision::DenyMfa
        );
        assert_eq!(
            decide(tx, &plain, "staff-1", Action::StudioWork),
            Decision::DenyScope
        );

        // Two credentials on different devices. Either signs a session in.
        store::sync_factors(
            tx,
            "staff-1",
            &[factor("f1", "device-a"), factor("f2", "device-b")],
        )
        .unwrap();
        let primary = sign_in(tx, "staff-1", "sub-staff-1", 70, Some(("f1", true)));
        assert_eq!(
            decide(tx, &primary, "staff-1", Action::ConsoleWork),
            Decision::Allow
        );
        let backup = sign_in(tx, "staff-1", "sub-staff-1", 60, Some(("f2", true)));
        assert_eq!(
            decide(tx, &backup, "staff-1", Action::ConsoleWork),
            Decision::Allow
        );

        // No user verification, an unknown credential, or evidence that arrives after
        // the session exists never counts.
        let unverified = sign_in(tx, "staff-1", "sub-staff-1", 50, Some(("f1", false)));
        assert_eq!(
            decide(tx, &unverified, "staff-1", Action::ConsoleWork),
            Decision::DenyMfa
        );
        let unknown = sign_in(tx, "staff-1", "sub-staff-1", 40, Some(("f9", true)));
        assert_eq!(
            decide(tx, &unknown, "staff-1", Action::ConsoleWork),
            Decision::DenyMfa
        );
        let late = sign_in(tx, "staff-1", "sub-staff-1", 30, None);
        store::record_login_evidence(
            tx,
            "staff-1",
            ISSUER,
            "sub-staff-1",
            SystemTime::now() - Duration::from_secs(30),
            "f1",
            true,
        )
        .unwrap();
        assert_eq!(
            decide(tx, &late, "staff-1", Action::ConsoleWork),
            Decision::DenyMfa
        );

        // One credential, or two on the same device, is not a backup.
        store::sync_factors(tx, "solo-1", &[factor("s1", "device-a")]).unwrap();
        let solo = sign_in(tx, "solo-1", "sub-solo-1", 20, Some(("s1", true)));
        assert_eq!(
            decide(tx, &solo, "solo-1", Action::ConsoleWork),
            Decision::DenyMfa
        );
        store::sync_factors(
            tx,
            "twin-1",
            &[factor("t1", "device-a"), factor("t2", "device-a")],
        )
        .unwrap();
        let twin = sign_in(tx, "twin-1", "sub-twin-1", 10, Some(("t1", true)));
        assert_eq!(
            decide(tx, &twin, "twin-1", Action::ConsoleWork),
            Decision::DenyMfa
        );

        // A credential the adapter cannot attest to a device never counts.
        let mut unattested = factor("u2", "device-b");
        unattested.device_ref = None;
        add_user(
            tx,
            "blind-1",
            "internal",
            Some("staff"),
            Some("sub-blind-1"),
        );
        assert!(
            store::grant_platform(tx, "blind-1", "console.work", "officer-a", "grant-2").unwrap()
        );
        store::sync_factors(tx, "blind-1", &[factor("u1", "device-a"), unattested]).unwrap();
        let blind = sign_in(tx, "blind-1", "sub-blind-1", 5, Some(("u1", true)));
        assert_eq!(
            decide(tx, &blind, "blind-1", Action::ConsoleWork),
            Decision::DenyMfa
        );

        // Revoking the grant takes effect on the next request.
        assert!(
            store::revoke_platform(tx, "staff-1", "console.work", "officer-a", "grant-3").unwrap()
        );
        assert_eq!(
            decide(tx, &primary, "staff-1", Action::ConsoleWork),
            Decision::DenyScope
        );
        Ok(())
    })
    .await
    .unwrap();
    close(pool).await;
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_07_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn legacy_clients_keep_access_until_enforcement_and_are_denied_after() {
    let pool = connect().await;
    run(&pool, |tx| {
        add_user(tx, "old-staff", "internal", Some("staff"), None);
        add_user(
            tx,
            "linked-staff",
            "internal",
            Some("staff"),
            Some("sub-linked"),
        );
        let old = sign_in(tx, "old-staff", "none", 30, None);
        let linked = sign_in(tx, "linked-staff", "sub-linked", 20, None);
        for (id, token) in [("old-staff", &old), ("linked-staff", &linked)] {
            let actor = staff_actor(id, UserKind::Internal);
            let hash = auth::digest(token);
            // Mode off: the response the old client already receives.
            assert!(access::enforce_if(false, tx, &hash, &actor).is_ok());
        }
        let denied = |id: &str, token: &str| {
            access::enforce_if(
                true,
                tx,
                &auth::digest(token),
                &staff_actor(id, UserKind::Internal),
            )
        };
        assert!(matches!(
            denied("old-staff", &old),
            Err(CommandError::Unauthorized { .. })
        ));
        assert!(matches!(
            denied("linked-staff", &linked),
            Err(CommandError::Forbidden { .. })
        ));
        // Organizer and buyer work is not decided by this gate.
        add_user(tx, "buyer-x", "attendee", None, None);
        let bought = sign_in_app(tx, "buyer-x", "none", 10, None, SessionApp::Main);
        let buyer = staff_actor("buyer-x", UserKind::Attendee);
        assert!(access::enforce_if(true, tx, &auth::digest(&bought), &buyer).is_ok());
        Ok(())
    })
    .await
    .unwrap();
    close(pool).await;
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_07_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn the_permission_follows_the_session_app_and_provider_lists_do_not_lock_staff_out() {
    let pool = connect().await;
    run(&pool, |tx| {
        for (id, subject) in [
            ("console-only", "sub-console"),
            ("studio-only", "sub-studio"),
        ] {
            add_user(tx, id, "internal", Some("staff"), Some(subject));
            store::sync_factors(
                tx,
                id,
                &[factor("p1", "device-a"), factor("p2", "device-b")],
            )
            .unwrap();
        }
        add_user(tx, "officer-s", "internal", Some("owner"), Some("sub-off"));
        assert!(
            store::grant_platform(tx, "console-only", "console.work", "officer-s", "grant-s")
                .unwrap()
        );
        assert!(
            store::grant_platform(tx, "studio-only", "studio.work", "officer-s", "grant-s")
                .unwrap()
        );
        let check = |id: &str, token: &str| {
            access::enforce_if(
                true,
                tx,
                &auth::digest(token),
                &staff_actor(id, UserKind::Internal),
            )
        };
        let proof = Some(("p1", true));
        let console = sign_in_app(
            tx,
            "console-only",
            "sub-console",
            50,
            proof,
            SessionApp::Console,
        );
        let studio = sign_in_app(
            tx,
            "studio-only",
            "sub-studio",
            40,
            proof,
            SessionApp::Studio,
        );
        assert!(check("console-only", &console).is_ok());
        assert!(check("studio-only", &studio).is_ok());
        // A session issued for the other staff app never borrows its permission.
        let wrong_studio = sign_in_app(
            tx,
            "console-only",
            "sub-console",
            30,
            proof,
            SessionApp::Studio,
        );
        let wrong_console = sign_in_app(
            tx,
            "studio-only",
            "sub-studio",
            20,
            proof,
            SessionApp::Console,
        );
        assert!(matches!(
            check("console-only", &wrong_studio),
            Err(CommandError::Forbidden { .. })
        ));
        assert!(matches!(
            check("studio-only", &wrong_console),
            Err(CommandError::Forbidden { .. })
        ));

        // A partial provider answer revokes locally, and a complete one restores it for
        // the same generation without a new recovery.
        store::sync_factors(tx, "studio-only", &[factor("p1", "device-a")]).unwrap();
        let degraded = sign_in_app(
            tx,
            "studio-only",
            "sub-studio",
            10,
            proof,
            SessionApp::Studio,
        );
        assert!(matches!(
            check("studio-only", &degraded),
            Err(CommandError::Forbidden { .. })
        ));
        store::sync_factors(
            tx,
            "studio-only",
            &[factor("p1", "device-a"), factor("p2", "device-b")],
        )
        .unwrap();
        let restored = sign_in_app(
            tx,
            "studio-only",
            "sub-studio",
            5,
            proof,
            SessionApp::Studio,
        );
        assert!(check("studio-only", &restored).is_ok());
        Ok(())
    })
    .await
    .unwrap();
    close(pool).await;
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_07_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn adapter_evidence_is_recorded_only_when_the_token_and_provider_agree() {
    let pool = connect().await;
    run(&pool, |tx| {
        add_user(
            tx,
            "staff-2",
            "internal",
            Some("staff"),
            Some("sub-staff-2"),
        );
        assert!(
            store::grant_platform(tx, "staff-2", "console.work", "officer-9", "grant-1").unwrap()
        );
        Ok(())
    })
    .await
    .unwrap();
    let provider = FakeProvider::with(&[("p1", "device-a"), ("p2", "device-b")]);
    let attempt =
        |age: u64, amr: &[&str], attested: Option<Attestation>, provider: &Arc<FakeProvider>| {
            let provider = provider.clone();
            let pool = pool.clone();
            let amr: Vec<String> = amr.iter().map(|value| (*value).to_owned()).collect();
            async move {
                *provider.attestation.lock().unwrap() = attested;
                let at = SystemTime::now() - Duration::from_secs(age);
                let recorded = attest_login(
                    &pool,
                    provider.clone(),
                    ISSUER.into(),
                    "sub-staff-2".into(),
                    at,
                    LoginClaims { amr, acr: None },
                )
                .await
                .unwrap();
                let token = run(&pool, move |tx| {
                    sessions::create_session(tx, "staff-2", SessionApp::Console, at)
                })
                .await
                .unwrap();
                let decision = run(&pool, move |tx| {
                    Ok(decide(tx, &token, "staff-2", Action::ConsoleWork))
                })
                .await
                .unwrap();
                (recorded, decision)
            }
        };
    let verified = || {
        Some(Attestation {
            credential_ref: "p1".into(),
            user_verified: true,
        })
    };
    // The multi-factor claim alone proves nothing about user verification.
    assert_eq!(
        attempt(50, &["mfa"], None, &provider).await,
        (false, Decision::DenyMfa)
    );
    // Attested verification without the multi-factor claim is not trusted either.
    assert_eq!(
        attempt(40, &["pwd"], verified(), &provider).await,
        (false, Decision::DenyMfa)
    );
    let unverified = Some(Attestation {
        credential_ref: "p1".into(),
        user_verified: false,
    });
    assert_eq!(
        attempt(30, &["mfa"], unverified, &provider).await,
        (false, Decision::DenyMfa)
    );
    // Both agree and the inventory holds a separate backup.
    assert_eq!(
        attempt(20, &["user", "mfa"], verified(), &provider).await,
        (true, Decision::Allow)
    );
    // A provider that cannot be reached leaves no evidence, and the inventory is kept.
    let down = FakeProvider::with(&[("p1", "device-a"), ("p2", "device-b")]);
    down.down.store(true, Ordering::SeqCst);
    assert_eq!(
        attempt(10, &["mfa"], verified(), &down).await,
        (false, Decision::DenyMfa)
    );
    let check = run(&pool, |tx| {
        let active: i64 = tx
            .query_one(
                "SELECT count(*) FROM identity.mfa_factors WHERE revoked_at IS NULL",
                &[],
            )?
            .try_get(0)?;
        Ok(active)
    })
    .await
    .unwrap();
    assert_eq!(check, 2);
    close(pool).await;
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_07_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn owner_recovery_revokes_old_access_and_reopens_only_after_two_new_passkeys() {
    let pool = connect().await;
    run(&pool, |tx| {
        add_user(
            tx,
            "staff-3",
            "internal",
            Some("staff"),
            Some("sub-staff-3"),
        );
        add_user(
            tx,
            "officer-1",
            "internal",
            Some("owner"),
            Some("sub-officer-1"),
        );
        add_user(
            tx,
            "officer-2",
            "internal",
            Some("owner"),
            Some("sub-officer-2"),
        );
        assert!(
            store::grant_platform(tx, "staff-3", "console.work", "officer-1", "grant-1").unwrap()
        );
        store::sync_factors(
            tx,
            "staff-3",
            &[factor("f1", "device-a"), factor("f2", "device-b")],
        )
        .unwrap();
        Ok(())
    })
    .await
    .unwrap();
    let old = run(&pool, |tx| {
        let token = sign_in(tx, "staff-3", "sub-staff-3", 100, Some(("f1", true)));
        assert_eq!(
            decide(tx, &token, "staff-3", Action::ConsoleWork),
            Decision::Allow
        );
        Ok(token)
    })
    .await
    .unwrap();
    let old_hash = auth::digest(&old);

    // A case needs an independent second officer. The account cannot open its own.
    run(&pool, |tx| {
        assert!(!store::open_recovery(tx, "staff-3", "staff-3", "case-1").unwrap());
        assert!(store::open_recovery(tx, "staff-3", "officer-1", "case-1").unwrap());
        assert!(
            !store::open_recovery(tx, "staff-3", "officer-2", "case-2").unwrap(),
            "one case at a time"
        );
        assert!(!store::open_recovery(tx, "staff-3", "officer-2", "case-1").unwrap());
        Ok(())
    })
    .await
    .unwrap();
    // MFA stops at once, before anything is revoked.
    run(&pool, {
        let old = old.clone();
        move |tx| {
            assert_eq!(
                decide(tx, &old, "staff-3", Action::ConsoleWork),
                Decision::DenyMfa
            );
            // Failure, the opener and the account itself cannot verify the owner.
            assert_eq!(
                store::record_owner_verification(tx, "staff-3", "case-1", "officer-2", false)
                    .unwrap(),
                Verification::FailureRecorded
            );
            assert_eq!(
                store::record_owner_verification(tx, "staff-3", "case-1", "officer-1", true)
                    .unwrap(),
                Verification::Refused
            );
            assert_eq!(
                store::record_owner_verification(tx, "staff-3", "case-1", "staff-3", true).unwrap(),
                Verification::Refused
            );
            assert_eq!(
                store::record_owner_verification(tx, "staff-3", "case-9", "officer-2", true)
                    .unwrap(),
                Verification::Refused
            );
            let sessions_left: i64 = tx
                .query_one(
                    "SELECT count(*) FROM accounts.sessions WHERE user_id='staff-3'",
                    &[],
                )?
                .try_get(0)?;
            assert_eq!(sessions_left, 1);
            // Nothing reopens while the owner is unverified, even by enrolling.
            store::sync_factors(
                tx,
                "staff-3",
                &[factor("n1", "device-c"), factor("n2", "device-d")],
            )
            .unwrap();
            let still = tx
                .query_one(
                    "SELECT count(*) FROM identity.mfa_factors WHERE provider_ref IN ('n1','n2')",
                    &[],
                )?
                .try_get::<_, i64>(0)?;
            assert_eq!(still, 0);
            Ok(())
        }
    })
    .await
    .unwrap();

    // The owner is verified: application sessions go and the generation advances.
    run(&pool, move |tx| {
        assert_eq!(store::record_owner_verification(tx, "staff-3", "case-1", "officer-2", true).unwrap(), Verification::Verified);
        let sessions_left: i64 = tx.query_one("SELECT count(*) FROM accounts.sessions WHERE user_id='staff-3'", &[])?.try_get(0)?;
        assert_eq!(sessions_left, 0);
        assert_eq!(decide(tx, &old, "staff-3", Action::ConsoleWork), Decision::DenyIdentity);
        let (generation, phase): (i64, String) = {
            let row = tx.query_one("SELECT generation, phase FROM identity.access_state s JOIN identity.user_refs r ON r.id=s.user_id WHERE r.legacy_user_id='staff-3'", &[])?;
            (row.try_get(0)?, row.try_get(1)?)
        };
        assert_eq!((generation, phase.as_str()), (2, "revoke"));
        assert_eq!(store::record_owner_verification(tx, "staff-3", "case-1", "officer-2", true).unwrap(), Verification::Refused, "repeat");
        // A session issued now, even with the old credential's evidence, stays closed.
        let attempt = sign_in(tx, "staff-3", "sub-staff-3", 90, Some(("f1", true)));
        assert_eq!(decide(tx, &attempt, "staff-3", Action::ConsoleWork), Decision::DenyMfa);
        let still_bound: i64 = tx.query_one("SELECT count(*) FROM identity.session_proofs WHERE token_hash=$1", &[&old_hash])?.try_get(0)?;
        assert_eq!(still_bound, 0);
        Ok(())
    })
    .await
    .unwrap();

    // Provider revocation is confirmed only for what the adapter proved, and can repeat.
    let provider = FakeProvider::with(&[("f1", "device-a"), ("f2", "device-b")]);
    provider.remove_fails.store(true, Ordering::SeqCst);
    provider.sessions_fail.store(true, Ordering::SeqCst);
    let phase = revoke_provider_access(&pool, provider.clone(), "staff-3".into(), "case-1".into())
        .await
        .unwrap();
    assert_eq!(phase, Phase::Revoke, "nothing confirmed");
    provider.remove_fails.store(false, Ordering::SeqCst);
    let phase = revoke_provider_access(&pool, provider.clone(), "staff-3".into(), "case-1".into())
        .await
        .unwrap();
    assert_eq!(phase, Phase::Revoke, "provider sessions still unconfirmed");
    provider.sessions_fail.store(false, Ordering::SeqCst);
    let phase = revoke_provider_access(&pool, provider.clone(), "staff-3".into(), "case-1".into())
        .await
        .unwrap();
    assert_eq!(phase, Phase::Enroll);
    assert_eq!(
        revoke_provider_access(&pool, provider.clone(), "staff-3".into(), "case-1".into())
            .await
            .unwrap(),
        Phase::Enroll,
        "repeat"
    );

    // One credential, or two on the same device, does not reopen access.
    run(&pool, |tx| {
        assert_eq!(store::sync_factors(tx, "staff-3", &[factor("n1", "device-c")]).unwrap().phase, Phase::Enroll);
        assert_eq!(
            store::sync_factors(tx, "staff-3", &[factor("n1", "device-c"), factor("n2", "device-c")]).unwrap().phase,
            Phase::Enroll
        );
        let session = sign_in(tx, "staff-3", "sub-staff-3", 80, Some(("n1", true)));
        assert_eq!(decide(tx, &session, "staff-3", Action::ConsoleWork), Decision::DenyMfa);
        // A second, separate device completes the case. Revoked old credentials stay revoked.
        let state = store::sync_factors(tx, "staff-3", &[factor("n1", "device-c"), factor("n3", "device-d"), factor("f1", "device-a")]).unwrap();
        assert_eq!(state.phase, Phase::Active);
        assert_eq!((state.generation, state.case_ref.as_deref()), (2, Some("case-1")));
        let fresh = sign_in(tx, "staff-3", "sub-staff-3", 70, Some(("n3", true)));
        assert_eq!(decide(tx, &fresh, "staff-3", Action::ConsoleWork), Decision::Allow);
        let revived = sign_in(tx, "staff-3", "sub-staff-3", 60, Some(("f1", true)));
        assert_eq!(decide(tx, &revived, "staff-3", Action::ConsoleWork), Decision::DenyMfa);
        // A session from before the recovery, if one survived, is generation 1 and denied.
        tx.execute("UPDATE identity.session_proofs SET generation = 1, case_ref = NULL WHERE token_hash = $1", &[&auth::digest(&fresh)])?;
        assert_eq!(decide(tx, &fresh, "staff-3", Action::ConsoleWork), Decision::DenyIdentity);
        Ok(())
    })
    .await
    .unwrap();

    // A second recovery on the same account. Late evidence for case-1 cannot move case-2.
    run(&pool, |tx| {
        assert!(!store::open_recovery(tx, "staff-3", "officer-1", "case-1").unwrap(), "case reference is single use");
        assert!(store::open_recovery(tx, "staff-3", "officer-1", "case-2").unwrap());
        assert_eq!(store::record_owner_verification(tx, "staff-3", "case-2", "officer-2", true).unwrap(), Verification::Verified);
        let late = store::confirm_provider_revocation(
            tx,
            "staff-3",
            "case-1",
            store::ProviderRevocation { sessions_revoked: true, factors_revoked: true },
        )
        .unwrap();
        assert_eq!(late, Phase::Revoke);
        let waiting: bool = tx.query_one("SELECT provider_factors_revoked_at IS NULL FROM identity.recovery_cases WHERE case_ref='case-2'", &[])?.try_get(0)?;
        assert!(waiting);
        Ok(())
    })
    .await
    .unwrap();
    close(pool).await;
}

/// S9: the account behind a reviewed Studio replay needs an active `studio.work` grant
/// while enforcement is on. With it off, the answer is what it was before F01-07.
#[tokio::test]
#[ignore = "requires KEMXTRI_F01_07_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn studio_replay_origin_needs_a_studio_grant_only_while_enforced() {
    let pool = connect().await;
    run(&pool, |tx| {
        for (id, subject) in [
            ("replay-granted", Some("sub-replay-granted")),
            ("replay-plain", Some("sub-replay-plain")),
            ("replay-console", Some("sub-replay-console")),
            ("replay-revoked", Some("sub-replay-revoked")),
            ("replay-legacy", None),
            ("replay-fresh", Some("sub-replay-fresh")),
            ("officer-s9", Some("sub-officer-s9")),
        ] {
            add_user(tx, id, "internal", Some("staff"), subject);
        }
        add_user(
            tx,
            "replay-buyer",
            "attendee",
            None,
            Some("sub-replay-buyer"),
        );
        // Access state exists once an account has signed in. "replay-fresh" never has.
        for (id, subject) in [
            ("replay-granted", "sub-replay-granted"),
            ("replay-plain", "sub-replay-plain"),
            ("replay-console", "sub-replay-console"),
            ("replay-revoked", "sub-replay-revoked"),
            ("replay-legacy", "none"),
        ] {
            sign_in_app(tx, id, subject, 30, None, SessionApp::Studio);
        }
        assert!(
            store::grant_platform(tx, "replay-granted", "studio.work", "officer-s9", "g-1")
                .unwrap()
        );
        assert!(
            store::grant_platform(tx, "replay-fresh", "studio.work", "officer-s9", "g-5").unwrap()
        );
        assert!(
            store::grant_platform(tx, "replay-console", "console.work", "officer-s9", "g-2")
                .unwrap()
        );
        assert!(
            store::grant_platform(tx, "replay-revoked", "studio.work", "officer-s9", "g-3")
                .unwrap()
        );
        assert!(
            store::revoke_platform(tx, "replay-revoked", "studio.work", "officer-s9", "g-4")
                .unwrap()
        );

        let origin = |enabled: bool, id: &str| {
            auth::studio_review_origin_if(enabled, tx, id, Some("device-s9".into())).unwrap()
        };
        // Enforcement on: only an active studio.work grant is accepted.
        let granted = origin(true, "replay-granted").expect("granted account accepted");
        assert_eq!(granted.user_id, "replay-granted");
        assert_eq!(granted.device_id.as_deref(), Some("device-s9"));
        for denied in [
            "replay-plain",
            "replay-console",
            "replay-revoked",
            "replay-legacy",
            "replay-fresh",
            "replay-buyer",
            "missing",
        ] {
            assert!(
                origin(true, denied).is_none(),
                "{denied} must be refused while enforced"
            );
        }
        // A disabled account stays refused even with the grant.
        tx.execute(
            "UPDATE accounts.users SET disabled = true WHERE id = 'replay-granted'",
            &[],
        )?;
        assert!(origin(true, "replay-granted").is_none());
        tx.execute(
            "UPDATE accounts.users SET disabled = false WHERE id = 'replay-granted'",
            &[],
        )?;

        // Enforcement off: unchanged. Every active internal account is accepted, grant or not,
        // and the non-internal and unknown accounts are refused as before.
        for accepted in [
            "replay-granted",
            "replay-plain",
            "replay-console",
            "replay-revoked",
            "replay-legacy",
            "replay-fresh",
        ] {
            let actor =
                origin(false, accepted).unwrap_or_else(|| panic!("{accepted} accepted while off"));
            assert_eq!(actor.user_id, accepted);
            assert_eq!(actor.kind, UserKind::Internal);
            assert_eq!(actor.role, Some(Role::Staff));
            assert_eq!(actor.device_id.as_deref(), Some("device-s9"));
        }
        for denied in ["replay-buyer", "missing"] {
            assert!(origin(false, denied).is_none());
        }
        // The grant decision itself, without a session, matches the work decision's scope.
        assert_eq!(
            store::decide_grant(tx, "replay-granted", Action::StudioWork).unwrap(),
            Decision::Allow
        );
        assert_eq!(
            store::decide_grant(tx, "replay-granted", Action::ConsoleWork).unwrap(),
            Decision::DenyScope
        );
        assert_eq!(
            store::decide_grant(tx, "replay-legacy", Action::StudioWork).unwrap(),
            Decision::DenyIdentity
        );
        Ok(())
    })
    .await
    .unwrap();
    close(pool).await;
}
