use std::time::{Duration, SystemTime};

use axum::http::{HeaderMap, HeaderValue, header};
use kemxtri_api::{
    auth::{
        self,
        policy::{OidcIdentity, SessionApp},
        store::{self, IdentityLogin, LinkEvidence},
    },
    services,
};
use kemxtri_postgres::{Pool, SYSTEM_MIGRATIONS, migrate, run};

const LEGACY: &str = "legacy-password";
const ISSUER: &str = "https://identity.example.test";
const ORIGIN: &str = "https://organizer.example.test";

fn login(subject: &str) -> IdentityLogin<'_> {
    let now = SystemTime::now();
    IdentityLogin {
        identity: OidcIdentity {
            issuer: ISSUER,
            subject,
        },
        verified_email: Some("organizer@example.test"),
        name: Some("Synthetic organizer"),
        authenticated_at: now,
        started_at: now,
    }
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_06_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn linking_preserves_identity_and_history_and_revokes_legacy_credentials() {
    let pool = tokio::task::spawn_blocking(|| {
        let pool = Pool::connect(&std::env::var("KEMXTRI_F01_06_DATABASE_URL").unwrap()).unwrap();
        let mut accounts_v1 = auth::MIGRATIONS;
        accounts_v1.steps = &auth::MIGRATIONS.steps[..1];
        let mut modules = vec![SYSTEM_MIGRATIONS, accounts_v1];
        modules.extend(services::migrations());
        migrate(&pool, &modules).unwrap();
        pool
    })
    .await
    .unwrap();
    let old_token = auth::token();
    let old_hash = auth::digest(&old_token);
    let history = run(&pool, move |tx| {
        tx.execute("INSERT INTO accounts.users(id,email,name,password,verified,kind)
                    VALUES ($1,'organizer@example.test','Previous name','fixture-password-marker',true,'organizer')", &[&LEGACY])?;
        tx.execute("INSERT INTO organizer.profiles (user_id,name,updated_at_ms,changed_by,changed_at_ms)
                    VALUES ($1,'Preserved profile',42,$1,42)", &[&LEGACY])?;
        tx.execute("INSERT INTO accounts.sessions (token_hash,user_id,expires_at)
                    VALUES ($1,$2,now()+interval '7 days'), ('other-fixture-session',$2,now()+interval '7 days')", &[&old_hash,&LEGACY])?;
        tx.execute("INSERT INTO accounts.links (token_hash,user_id,purpose,expires_at)
                    VALUES ('fixture-reset',$1,'reset',now()+interval '1 hour')", &[&LEGACY])?;
        tx.batch("INSERT INTO accounts.users (id,email,name,verified,kind,role,google_subject)
                  VALUES ('legacy-google','google@example.test','Synthetic Google',true,'organizer',NULL,'old-google-subject'),
                         ('legacy-invite','invite@example.test','Synthetic Invitation',true,'internal','staff',NULL);
                  INSERT INTO accounts.links (token_hash,user_id,purpose,expires_at)
                  VALUES ('fixture-v1-invitation','legacy-invite','reset',now()+interval '1 hour');")?;
        let projection = tx.query_one("SELECT id::text FROM identity.user_refs WHERE legacy_user_id=$1", &[&LEGACY])?;
        Ok(projection.try_get::<_, String>(0)?)
    }).await.unwrap();
    tokio::task::spawn_blocking({
        let pool = pool.clone();
        move || {
            let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
            modules.extend(services::migrations());
            let applied = migrate(&pool, &modules).unwrap();
            assert_eq!(
                applied.iter().map(|step| step.version).collect::<Vec<_>>(),
                [2, 3]
            );
        }
    })
    .await
    .unwrap();

    let cookie_name = "__Host-kemxtri-organizer";
    let mut old = HeaderMap::new();
    old.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!("{cookie_name}={old_token}")).unwrap(),
    );
    run(&pool, {
        let old = old.clone();
        move |tx| {
            assert_eq!(auth::authenticate(tx, &old, cookie_name)?.user_id, LEGACY);
            assert_eq!(
                store::login(tx, &login("email-only"), SessionApp::Organizer, None)?,
                None
            );
            assert!(
                tx.query_opt(
                    "SELECT 1 FROM accounts.links WHERE token_hash='fixture-v1-invitation'",
                    &[]
                )?
                .is_none()
            );
            assert!(
                tx.query_opt(
                    "SELECT 1 FROM accounts.users WHERE id='legacy-invite' AND password IS NULL",
                    &[]
                )?
                .is_some()
            );
            let google = || login("oidc-google");
            assert_eq!(
                store::login(
                    tx,
                    &google(),
                    SessionApp::Organizer,
                    Some(LinkEvidence::Google("old-google-subject"))
                )?,
                None
            );
            tx.execute(
                "UPDATE accounts.users SET google_subject_proven=true WHERE id='legacy-google'",
                &[],
            )?;
            assert_eq!(
                store::login(
                    tx,
                    &google(),
                    SessionApp::Organizer,
                    Some(LinkEvidence::Google("old-google-subject"))
                )?
                .as_deref(),
                Some("legacy-google")
            );
            Ok(())
        }
    })
    .await
    .unwrap();

    let rollback = run(&pool, |tx| {
        assert_eq!(
            store::login(
                tx,
                &login("oidc-password"),
                SessionApp::Organizer,
                Some(LinkEvidence::Password(LEGACY))
            )?
            .as_deref(),
            Some(LEGACY)
        );
        Err::<(), _>(kemxtri_postgres::error::CommandError::signed_out())
    })
    .await;
    assert!(rollback.is_err());

    let session = run(&pool, {
        let old = old.clone();
        move |tx| {
            assert_eq!(auth::authenticate(tx, &old, cookie_name)?.user_id, LEGACY);
            let proof = login("oidc-password");
            assert_eq!(
                store::login(
                    tx,
                    &proof,
                    SessionApp::Organizer,
                    Some(LinkEvidence::Password(LEGACY))
                )?
                .as_deref(),
                Some(LEGACY)
            );
            store::create_session(tx, LEGACY, SessionApp::Organizer, proof.authenticated_at)
        }
    })
    .await
    .unwrap();

    run(&pool, move |tx| {
        assert!(auth::authenticate(tx, &old, cookie_name).is_err());
        let preserved = tx.query_one("SELECT r.id::text, p.name, p.updated_at_ms,
          (SELECT count(*) FROM accounts.sessions WHERE user_id=$1 AND application IS NULL),
          (SELECT count(*) FROM accounts.links WHERE user_id=$1)
          FROM identity.user_refs r JOIN organizer.profiles p ON p.user_id=r.legacy_user_id WHERE r.legacy_user_id=$1", &[&LEGACY])?;
        assert_eq!(preserved.try_get::<_, String>(0)?, history);
        assert_eq!(preserved.try_get::<_, String>(1)?, "Preserved profile");
        assert_eq!(preserved.try_get::<_, i64>(2)?, 42);
        assert_eq!(preserved.try_get::<_, i64>(3)?, 0);
        assert_eq!(preserved.try_get::<_, i64>(4)?, 0);

        let mut cookie = HeaderMap::new();
        cookie.insert(header::COOKIE, HeaderValue::from_str(&format!("{cookie_name}={session}")).unwrap());
        assert_eq!(auth::authenticate(tx, &cookie, cookie_name)?.user_id, LEGACY);
        let mut bearer = HeaderMap::new();
        bearer.insert(header::AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {session}")).unwrap());
        assert!(auth::authenticate(tx, &bearer, "").is_err());
        assert_eq!(store::login(tx, &login("oidc-password"), SessionApp::Organizer, None)?.as_deref(), Some(LEGACY));
        assert_eq!(store::login(tx, &login("other-subject"), SessionApp::Organizer, Some(LinkEvidence::Password(LEGACY)))?, None);
        Ok(())
    }).await.unwrap();
    run(&pool, |tx| {
        tx.execute("INSERT INTO accounts.users(id,email,name,password,verified,kind)
                    VALUES ('race-a','race-a@example.test','Synthetic A','fixture-password-marker',true,'organizer'),
                           ('race-b','race-b@example.test','Synthetic B','fixture-password-marker',true,'organizer')", &[])?;
        Ok(())
    }).await.unwrap();
    let link = |legacy_id: &'static str| {
        run(&pool, move |tx| {
            store::login(
                tx,
                &login("racing-subject"),
                SessionApp::Organizer,
                Some(LinkEvidence::Password(legacy_id)),
            )
        })
    };
    let (first, second) = tokio::join!(link("race-a"), link("race-b"));
    let (first, second) = (first.unwrap(), second.unwrap());
    assert_ne!(first.is_some(), second.is_some());
    let recovery_id = if first.is_none() { "race-a" } else { "race-b" };
    let code = store::issue_recovery(
        &pool,
        recovery_id.into(),
        "fixture-reviewer".into(),
        "F01-06-case".into(),
    )
    .await
    .unwrap()
    .unwrap();
    run(&pool, move |tx| {
        let login = login("oidc-via-recovery");
        let hash = auth::digest(&code);
        assert_eq!(store::login(tx, &login, SessionApp::Organizer, Some(LinkEvidence::Recovery(&hash)))?.as_deref(), Some(recovery_id));
        assert_eq!(tx.query_one("SELECT count(*) FROM accounts.links WHERE token_hash=$1", &[&hash])?.try_get::<_, i64>(0)?, 0);
        assert_eq!(tx.query_one("SELECT count(*) FROM audit.audit_logs WHERE action='issue' AND target_ref->>'case_ref'='F01-06-case'", &[])?.try_get::<_, i64>(0)?, 1);
        Ok(())
    }).await.unwrap();
    run(&pool, |tx| {
        for (app, cookie_name, lifetime) in [
            (SessionApp::Main, Some("__Host-kemxtri-marketplace"), 604_800i32),
            (SessionApp::Organizer, Some("__Host-kemxtri-organizer"), 28_800),
            (SessionApp::Team, Some("__Host-kemxtri-team"), 28_800),
            (SessionApp::Console, None, 28_800),
            (SessionApp::Studio, None, 28_800),
        ] {
            let mut headers = HeaderMap::new();
            let token = auth::token();
            let hash = auth::digest(&token);
            if let Some(name) = cookie_name {
                headers.insert(header::COOKIE, HeaderValue::from_str(&format!("{name}={token}")).unwrap());
            } else {
                headers.insert(header::AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {token}")).unwrap());
            }
            let cookie_name = cookie_name.unwrap_or("");
            tx.execute("INSERT INTO accounts.sessions
                      (token_hash, user_id, application, authenticated_at, last_activity_at, expires_at)
                      VALUES ($1,$2,$3,now()-make_interval(secs => $4::int),now(),now()+interval '1 day')",
                       &[&hash, &LEGACY, &app.as_str(), &(lifetime-10)])?;
            assert_eq!(auth::authenticate(tx, &headers, cookie_name)?.user_id, LEGACY);
            tx.execute("UPDATE accounts.sessions SET authenticated_at=now()-make_interval(secs => $2::int)
                        WHERE token_hash=$1", &[&hash, &lifetime])?;
            assert!(auth::authenticate(tx, &headers, cookie_name).is_err());

            tx.execute("UPDATE accounts.sessions SET authenticated_at=now()-interval '1 hour',
                        last_activity_at=now()-interval '29 minutes 50 seconds' WHERE token_hash=$1", &[&hash])?;
            assert_eq!(auth::authenticate(tx, &headers, cookie_name)?.user_id, LEGACY);
            tx.execute("UPDATE accounts.sessions SET last_activity_at=now()-interval '30 minutes'
                        WHERE token_hash=$1", &[&hash])?;
            assert_eq!(auth::authenticate(tx, &headers, cookie_name).is_ok(), app == SessionApp::Main);
        }
        Ok(())
    }).await.unwrap();
    // A returning person who first signs in with another email gets a new
    // account. Support finds the refusal, releases the identity, and activation works.
    let returning = || IdentityLogin {
        verified_email: Some("new-address@example.test"),
        ..login("returning-subject")
    };
    let created = run(&pool, move |tx| {
        tx.execute("INSERT INTO accounts.users(id,email,name,password,verified,kind)
                    VALUES ('returning','returning@example.test','Synthetic returning','fixture-password-marker',true,'organizer')", &[])?;
        let created = store::login(tx, &returning(), SessionApp::Organizer, None)?.unwrap();
        assert_eq!(store::login(tx, &returning(), SessionApp::Organizer, Some(LinkEvidence::Password("returning")))?, None);
        let refused = tx.query_one("SELECT target_ref->>'user_id', outcome FROM audit.audit_logs
                                    WHERE reason='identity_already_linked' AND target_ref->>'user_id'=$1", &[&created])?;
        assert_eq!(refused.try_get::<_, String>(1)?, "denied");
        for reason in ["email_in_use", "ownership_not_proven"] {
            assert!(tx.query_one("SELECT count(*) FROM audit.audit_logs
                                  WHERE target_type='oidc_identity' AND reason=$1", &[&reason])?.try_get::<_, i64>(0)? > 0);
        }
        Ok(created)
    })
    .await
    .unwrap();
    let release = |id: &str| {
        store::release_identity(
            &pool,
            id.into(),
            "fixture-reviewer".into(),
            "F01-06-release".into(),
        )
    };
    assert!(!release("returning").await.unwrap());
    assert!(!release(LEGACY).await.unwrap());
    assert!(release(&created).await.unwrap());
    assert!(!release(&created).await.unwrap());
    run(&pool, move |tx| {
        assert_eq!(store::login(tx, &returning(), SessionApp::Organizer, Some(LinkEvidence::Password("returning")))?.as_deref(), Some("returning"));
        assert!(tx.query_one("SELECT disabled AND oidc_subject IS NULL FROM accounts.users WHERE id=$1", &[&created])?.try_get::<_, bool>(0)?);
        tx.execute("INSERT INTO accounts.oidc_flows (state_hash,browser_hash,application,origin,nonce,provider_verifier,expires_at)
                    VALUES ('race-flow','race-browser','organizer',$1,'fixture-nonce','fixture-verifier',now()+interval '5 minutes')", &[&ORIGIN])?;
        Ok(())
    })
    .await
    .unwrap();

    // The returning person's identity is lost or misused. Unlinking keeps the
    // account and leaves a recovery code as the only way to link the next one.
    let unlink = |id: &str| {
        store::unlink_identity(
            &pool,
            id.into(),
            "fixture-reviewer".into(),
            "F01-06-unlink".into(),
        )
    };
    run(&pool, |tx| {
        tx.execute(
            "UPDATE accounts.users SET google_subject='returning-google', google_subject_proven=true
             WHERE id='returning'",
            &[],
        )?;
        store::create_session(tx, "returning", SessionApp::Organizer, SystemTime::now())?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(!unlink("missing").await.unwrap());
    assert!(unlink("returning").await.unwrap());
    assert!(!unlink("returning").await.unwrap());
    let code = store::issue_recovery(
        &pool,
        "returning".into(),
        "fixture-reviewer".into(),
        "F01-06-unlink".into(),
    )
    .await
    .unwrap()
    .unwrap();
    run(&pool, move |tx| {
        assert!(tx.query_one("SELECT password IS NULL AND google_subject IS NULL AND oidc_subject IS NULL
                                    AND legacy_password_recovery_required
                             FROM accounts.users WHERE id='returning'", &[])?.try_get::<_, bool>(0)?);
        assert_eq!(tx.query_one("SELECT count(*) FROM accounts.sessions WHERE user_id='returning'", &[])?.try_get::<_, i64>(0)?, 0);
        assert_ne!(store::login(tx, &returning(), SessionApp::Organizer, None)?.as_deref(), Some("returning"));
        let replacement = IdentityLogin {
            verified_email: Some("returning@example.test"),
            ..login("replacement-subject")
        };
        for evidence in [
            LinkEvidence::Password("returning"),
            LinkEvidence::Google("returning-google"),
        ] {
            assert_eq!(store::login(tx, &replacement, SessionApp::Organizer, Some(evidence))?, None);
        }
        let hash = auth::digest(&code);
        assert_eq!(store::login(tx, &replacement, SessionApp::Organizer, Some(LinkEvidence::Recovery(&hash)))?.as_deref(), Some("returning"));
        assert_eq!(tx.query_one("SELECT count(*) FROM audit.audit_logs WHERE action='unlink' AND target_ref->>'case_ref'='F01-06-unlink'", &[])?.try_get::<_, i64>(0)?, 1);
        Ok(())
    })
    .await
    .unwrap();

    // The relinked account has neither earlier credential, but it has history,
    // so it must not pass for an account that sign-in created.
    assert!(!release("returning").await.unwrap());
    // Unlinking a disabled account removes the identity and leaves it disabled.
    run(&pool, |tx| {
        tx.execute(
            "UPDATE accounts.users SET disabled=true WHERE id='returning'",
            &[],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(unlink("returning").await.unwrap());
    run(&pool, |tx| {
        assert!(
            tx.query_one(
                "SELECT disabled AND oidc_subject IS NULL FROM accounts.users WHERE id='returning'",
                &[]
            )?
            .try_get::<_, bool>(0)?
        );
        Ok(())
    })
    .await
    .unwrap();

    // Logout while a callback is attaching a session waits for it and ends it.
    let (attached, wait_attached) = tokio::sync::oneshot::channel();
    let callback = run(&pool, move |tx| {
        tx.query_one(
            "SELECT 1 FROM accounts.oidc_flows WHERE state_hash='race-flow' FOR UPDATE",
            &[],
        )?;
        let session = store::create_session(tx, LEGACY, SessionApp::Organizer, SystemTime::now())?;
        let hash = auth::digest(&session);
        tx.execute(
            "UPDATE accounts.oidc_flows SET web_session_hash=$1 WHERE state_hash='race-flow'",
            &[&hash],
        )?;
        attached.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        Ok(hash)
    });
    let logout = async {
        wait_attached.await.unwrap();
        run(&pool, |tx| {
            store::cancel_web_flows(tx, ORIGIN, &["race-browser".to_owned()], "organizer")
        })
        .await
    };
    let (hash, logout) = tokio::join!(callback, logout);
    logout.unwrap();
    let hash = hash.unwrap();
    run(&pool, move |tx| {
        assert!(
            tx.query_opt(
                "SELECT 1 FROM accounts.sessions WHERE token_hash=$1",
                &[&hash]
            )?
            .is_none()
        );
        Ok(())
    })
    .await
    .unwrap();
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}
