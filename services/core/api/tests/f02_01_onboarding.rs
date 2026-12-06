//! F02-01 acceptance on a disposable PostgreSQL 17 database with synthetic data.
//!
//! Loads the Hub-shaped fixture (accounts and personal profiles, no tenant data),
//! upgrades it through the normal migrator, then exercises membership, drafts,
//! decision evidence and tenant isolation.

use kemxtri_api::{auth, services};
use kemxtri_organizer::onboarding::{
    Access, Kind, MAX_OPEN_DRAFTS, OWNER_PERMISSIONS, application, contexts, start_draft,
};
use kemxtri_postgres::{
    Audit, ModuleMigrations, Pool, SYSTEM_MIGRATIONS, Tx, error::CommandError, migrate, run,
};

const ALPHA: &str = "a2100000-0000-4000-8000-000000000001";
const BETA: &str = "legacy-beta";

async fn pool() -> Pool {
    tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F02_01_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap()
}

fn modules() -> Vec<ModuleMigrations> {
    let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
    modules.extend(services::migrations());
    modules
}

async fn apply(pool: &Pool, modules: Vec<ModuleMigrations>) -> usize {
    let pool = pool.clone();
    tokio::task::spawn_blocking(move || migrate(&pool, &modules))
        .await
        .unwrap()
        .unwrap()
        .len()
}

async fn count(pool: &Pool, sql: &'static str) -> i64 {
    run(pool, move |tx| Ok(tx.query_one(sql, &[])?.get::<_, i64>(0)))
        .await
        .unwrap()
}

/// Test identifiers live for the whole run, so `move` closures can share them.
fn keep(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

const ACCOUNTS_FINGERPRINT: &str =
    "SELECT md5(jsonb_agg(to_jsonb(u) ORDER BY id)::text) FROM accounts.users u";

async fn text(pool: &Pool, sql: &'static str) -> String {
    run(pool, move |tx| {
        Ok(tx.query_one(sql, &[])?.get::<_, String>(0))
    })
    .await
    .unwrap()
}

fn start(tx: &Tx<'_>, account: &str, key: &str, kind: Kind) -> Result<String, CommandError> {
    start_draft(tx, &Audit::new(account, 0), key, kind).map(|draft| draft.application_id)
}

fn refused<T: std::fmt::Debug>(result: Result<T, CommandError>) {
    assert!(
        matches!(result, Err(CommandError::Forbidden { .. })),
        "{result:?}"
    );
}

#[tokio::test]
#[ignore = "requires an empty disposable PostgreSQL 17 database"]
async fn membership_drafts_and_decisions_follow_evidence() {
    let pool = pool().await;
    // The Hub shape: accounts and profiles exist, tenants do not.
    let all = modules();
    let before_tenants: Vec<_> = all
        .iter()
        .copied()
        .take_while(|module| module.module != "hub_data")
        .collect();
    apply(&pool, before_tenants).await;
    run(&pool, move |tx| {
        tx.batch(include_str!(
            "../../modules/organizer/tests/fixtures/f02-01-legacy.sql"
        ))?;
        Ok(())
    })
    .await
    .unwrap();
    let accounts = count(&pool, "SELECT count(*) FROM accounts.users").await;
    let profiles = count(&pool, "SELECT count(*) FROM organizer.profiles").await;

    // Upgrade, then replay: the second run applies nothing and changes nothing.
    assert!(apply(&pool, modules()).await > 0);
    let snapshot = "SELECT (SELECT count(*) FROM accounts.users) * 1000000
        + (SELECT count(*) FROM identity.user_refs) * 100000
        + (SELECT count(*) FROM organizers.legacy_profiles) * 10000
        + (SELECT count(*) FROM organizers.organizers) * 1000
        + (SELECT count(*) FROM organizers.memberships) * 100
        + (SELECT count(*) FROM organizers.applications)";
    let after_upgrade = count(&pool, snapshot).await;
    assert_eq!(apply(&pool, modules()).await, 0);
    assert_eq!(count(&pool, snapshot).await, after_upgrade);
    assert_eq!(after_upgrade, accounts * 1_100_000 + profiles * 10_000);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM accounts.users").await,
        accounts
    );

    // A profile alone gives no membership, grant or decision.
    for sql in [
        "SELECT count(*) FROM organizers.membership_permissions",
        "SELECT count(*) FROM organizers.application_decisions",
    ] {
        assert_eq!(count(&pool, sql).await, 0, "{sql}");
    }

    let buyer = "legacy-buyer";
    let accounts_before = text(&pool, ACCOUNTS_FINGERPRINT).await;
    let (alpha_personal, alpha_company, org_personal, org_company) = run(&pool, move |tx| {
        assert!(contexts(tx, ALPHA)?.is_empty());
        assert!(contexts(tx, buyer)?.is_empty());
        let personal = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-1", Kind::Personal)?;
        assert!(!personal.replayed && personal.status == "draft");
        let company = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-2", Kind::Organization)?;
        assert_ne!(personal.organizer_id, company.organizer_id);
        Ok((
            personal.application_id,
            company.application_id,
            personal.organizer_id,
            company.organizer_id,
        ))
    })
    .await
    .unwrap();
    let [alpha_personal, alpha_company, org_personal, org_company] =
        [alpha_personal, alpha_company, org_personal, org_company].map(keep);

    run(&pool, move |tx| {
        // The same key returns the same draft and writes nothing.
        let again = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-1", Kind::Personal)?;
        assert!(again.replayed);
        assert_eq!(again.application_id, alpha_personal);
        // The same key for another kind is a conflict.
        assert!(matches!(
            start(tx, ALPHA, "alpha-1", Kind::Organization),
            Err(CommandError::Conflict { .. })
        ));
        // One owner membership with exactly the draft grants per draft.
        let mine = contexts(tx, ALPHA)?;
        assert_eq!(mine.len(), 2);
        let mut expected: Vec<String> = OWNER_PERMISSIONS.iter().map(|p| p.to_string()).collect();
        expected.sort();
        for context in &mine {
            assert_eq!(context.role, "owner");
            assert_eq!(context.status.as_deref(), Some("draft"));
            assert_eq!(context.permissions, expected);
        }
        assert_eq!(
            mine.iter().map(|c| c.kind.as_deref()).collect::<Vec<_>>(),
            [Some("personal"), Some("organization")]
        );
        // Contact prefill points at the owner's own Hub profile.
        let personal = application(tx, ALPHA, org_personal, alpha_personal, Access::Write)?;
        assert_eq!(personal.profile_ref.as_deref(), Some(ALPHA));
        assert_eq!(personal.kind, Kind::Personal);
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.organizers").await,
        2
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.memberships").await,
        2
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.applications").await,
        2
    );

    // Accounts of other kinds, and accounts with no profile.
    let (beta_app, beta_org, first_visit_app) = run(&pool, move |tx| {
        let beta = start_draft(tx, &Audit::new(BETA, 0), "beta-1", Kind::Organization)?;
        let first = start_draft(
            tx,
            &Audit::new("legacy-first-visit", 0),
            "fv-1",
            Kind::Personal,
        )?;
        let bought = start_draft(tx, &Audit::new(buyer, 0), "buyer-1", Kind::Personal)?;
        let staff = start(tx, "legacy-staff", "staff-1", Kind::Personal)?;
        assert_ne!(bought.application_id, staff);
        let first_application = application(
            tx,
            "legacy-first-visit",
            &first.organizer_id,
            &first.application_id,
            Access::Read,
        )?;
        assert_eq!(first_application.profile_ref, None);
        Ok((beta.application_id, beta.organizer_id, first.application_id))
    })
    .await
    .unwrap();
    let [beta_app, beta_org, first_visit_app] = [beta_app, beta_org, first_visit_app].map(keep);
    for refusal in [
        "legacy-pending",
        "legacy-disabled",
        "legacy-reviewer",
        "unknown-account",
    ] {
        run(&pool, move |tx| {
            refused(start(tx, refusal, "denied-1", Kind::Personal));
            Ok(())
        })
        .await
        .unwrap();
    }
    for key in ["", " padded", "k".repeat(101).as_str()] {
        let key = key.to_owned();
        run(&pool, move |tx| {
            assert!(matches!(
                start(tx, ALPHA, &key, Kind::Personal),
                Err(CommandError::Validation { .. })
            ));
            Ok(())
        })
        .await
        .unwrap();
    }

    // Isolation: the organizer comes from the stored draft, and every mismatch gets
    // the same refusal as an unknown id.
    run(&pool, move |tx| {
        application(tx, ALPHA, org_company, alpha_company, Access::Read)?;
        for (account, selected, id) in [
            (ALPHA, org_personal, alpha_company),
            (ALPHA, org_company, alpha_personal),
            (ALPHA, beta_org, beta_app),
            (BETA, org_personal, alpha_personal),
            (BETA, beta_org, alpha_personal),
            (buyer, beta_org, beta_app),
            ("legacy-first-visit", org_personal, first_visit_app),
            (ALPHA, org_personal, "not-a-uuid"),
            (ALPHA, "not-a-uuid", alpha_personal),
            (ALPHA, org_personal, "00000000-0000-4000-8000-000000000000"),
        ] {
            for access in [Access::Read, Access::Write] {
                refused(application(tx, account, selected, id, access));
            }
        }
        Ok(())
    })
    .await
    .unwrap();

    // A missing grant refuses the matching access and nothing else.
    run(&pool, move |tx| {
        tx.execute(
            "DELETE FROM organizers.membership_permissions
             WHERE permission = 'organizers.applications.write'
               AND membership_id IN (SELECT id FROM organizers.memberships WHERE organizer_id::text = $1)",
            &[&org_company],
        )?;
        application(tx, ALPHA, org_company, alpha_company, Access::Read)?;
        refused(application(tx, ALPHA, org_company, alpha_company, Access::Write));
        application(tx, ALPHA, org_personal, alpha_personal, Access::Write)?;
        Ok(())
    })
    .await
    .unwrap();

    // No decision, no approval. A migrated or new draft cannot be set approved.
    for (application_id, status) in [
        (alpha_personal, "approved"),
        (alpha_personal, "rejected"),
        (beta_app, "approved"),
    ] {
        let result = run(&pool, {
            let (id, status) = (application_id, status);
            move |tx| {
                tx.execute(
                    "UPDATE organizers.applications SET status = $2 WHERE id::text = $1",
                    &[&id, &status],
                )?;
                Ok(())
            }
        })
        .await;
        assert!(result.is_err(), "{status} without evidence");
    }
    let inserted = run(&pool, move |tx| {
        tx.execute(
            "INSERT INTO organizers.applications (organizer_id, kind, status, created_by)
             SELECT id, 'personal', 'approved', 'import' FROM organizers.organizers LIMIT 1",
            &[],
        )?;
        Ok(())
    })
    .await;
    assert!(inserted.is_err());

    // Sequential rounds keep their history; the latest settled outcome decides.
    run(&pool, move |tx| {
        for (round, outcome, source) in [(1, "revision_required", "ref-a-1"), (2, "approved", "ref-a-2")] {
            tx.execute(
                "INSERT INTO organizers.application_decisions
                     (organizer_id, application_id, round, outcome, decided_by, decided_at, reason, source_ref)
                 VALUES ($1::text::uuid, $2::text::uuid, $3, $4, 'legacy-reviewer', now(),
                         'Fixture evidence', $5)",
                &[&org_personal, &alpha_personal, &round, &outcome, &source],
            )?;
        }
        Ok(())
    })
    .await
    .unwrap();
    // Two outcomes in one round are a conflict, so neither can be applied.
    run(&pool, move |tx| {
        for (outcome, source) in [("approved", "ref-b-1"), ("rejected", "ref-b-2")] {
            tx.execute(
                "INSERT INTO organizers.application_decisions
                     (organizer_id, application_id, round, outcome, decided_by, decided_at, reason, source_ref)
                 VALUES ($1::text::uuid, $2::text::uuid, 1, $3, 'legacy-reviewer', now(),
                         'Fixture conflicting record', $4)",
                &[&beta_org, &beta_app, &outcome, &source],
            )?;
        }
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.decision_conflicts").await,
        1
    );
    for status in ["approved", "rejected"] {
        let result = run(&pool, {
            let id = beta_app;
            move |tx| {
                tx.execute(
                    "UPDATE organizers.applications SET status = $2 WHERE id::text = $1",
                    &[&id, &status],
                )?;
                Ok(())
            }
        })
        .await;
        assert!(result.is_err(), "conflicting {status}");
    }
    // The earlier round alone does not approve; the settled latest round does.
    let earlier_round = run(&pool, {
        let id = alpha_personal;
        move |tx| {
            tx.execute(
                "UPDATE organizers.applications SET status = 'revision_required' WHERE id::text = $1",
                &[&id],
            )?;
            Ok(())
        }
    })
    .await;
    assert!(
        earlier_round.is_err(),
        "round 1 is no longer the latest round"
    );
    run(&pool, move |tx| {
        tx.execute(
            "UPDATE organizers.applications SET status = 'approved' WHERE id::text = $1",
            &[&alpha_personal],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    // History cannot be rewritten.
    for sql in [
        "UPDATE organizers.application_decisions SET reason = 'changed'",
        "DELETE FROM organizers.application_decisions",
    ] {
        assert!(
            run(&pool, move |tx| Ok(tx.execute(sql, &[])?))
                .await
                .is_err()
        );
    }

    // One organizer's approval changes nothing on the same account's other tenant.
    run(&pool, move |tx| {
        let statuses: Vec<_> = contexts(tx, ALPHA)?
            .into_iter()
            .map(|c| (c.kind.unwrap_or_default(), c.status.unwrap_or_default()))
            .collect();
        assert_eq!(
            statuses,
            [
                ("personal".into(), "approved".into()),
                ("organization".into(), "draft".into())
            ]
        );
        assert_eq!(
            contexts(tx, BETA)?
                .iter()
                .map(|c| c.status.as_deref())
                .collect::<Vec<_>>(),
            [Some("draft")]
        );
        Ok(())
    })
    .await
    .unwrap();

    // A failure after the organizer rows are written leaves nothing behind.
    let organizers_before = count(&pool, "SELECT count(*) FROM organizers.organizers").await;
    let failed: Result<(), _> = run(&pool, move |tx| {
        start(tx, "legacy-staff", "rollback-1", Kind::Organization)?;
        tx.batch("SELECT 1 / 0")?;
        Ok(())
    })
    .await;
    assert!(failed.is_err());
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.organizers").await,
        organizers_before
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.draft_operations WHERE idempotency_key = 'rollback-1'"
        )
        .await,
        0
    );
    run(&pool, move |tx| {
        assert!(start(tx, "legacy-staff", "rollback-1", Kind::Organization).is_ok());
        Ok(())
    })
    .await
    .unwrap();

    // Two requests with one key at once create one draft.
    let racing = |pool: Pool| async move {
        run(&pool, move |tx| {
            start_draft(
                tx,
                &Audit::new("legacy-first-visit", 0),
                "race-1",
                Kind::Organization,
            )
            .map(|draft| (draft.organizer_id, draft.application_id, draft.replayed))
        })
        .await
    };
    let (left, right) = tokio::join!(racing(pool.clone()), racing(pool.clone()));
    let (left, right) = (left.unwrap(), right.unwrap());
    assert_eq!((&left.0, &left.1), (&right.0, &right.1));
    assert_eq!(
        left.2 as u8 + right.2 as u8,
        1,
        "exactly one request creates it"
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.draft_operations WHERE idempotency_key = 'race-1'"
        )
        .await,
        1
    );

    // An account cannot open drafts without limit.
    run(&pool, move |tx| {
        for index in 0..(MAX_OPEN_DRAFTS - 1) {
            start(tx, buyer, &format!("cap-{index}"), Kind::Personal)?;
        }
        assert_eq!(contexts(tx, buyer)?.len() as i64, MAX_OPEN_DRAFTS);
        assert!(matches!(
            start(tx, buyer, "cap-over", Kind::Personal),
            Err(CommandError::Conflict { .. })
        ));
        Ok(())
    })
    .await
    .unwrap();

    // The cap also holds when different keys arrive at once: one slot is left and
    // three requests compete for it.
    run(&pool, move |tx| {
        let mut index = 0;
        while (contexts(tx, "legacy-first-visit")?.len() as i64) < MAX_OPEN_DRAFTS - 1 {
            start(
                tx,
                "legacy-first-visit",
                &format!("pcap-{index}"),
                Kind::Personal,
            )?;
            index += 1;
        }
        Ok(())
    })
    .await
    .unwrap();
    let parallel = |key: &'static str| {
        let pool = pool.clone();
        async move {
            run(&pool, move |tx| {
                start(tx, "legacy-first-visit", key, Kind::Personal)
            })
            .await
        }
    };
    let (one, two, three) =
        tokio::join!(parallel("pcap-a"), parallel("pcap-b"), parallel("pcap-c"));
    let created = [one, two, three]
        .iter()
        .filter(|outcome| outcome.is_ok())
        .count();
    assert_eq!(created, 1, "only the last free slot is taken");
    let after = run(&pool, move |tx| contexts(tx, "legacy-first-visit")).await;
    assert_eq!(after.unwrap().len() as i64, MAX_OPEN_DRAFTS);

    // Revocation closes the context, the grant check and the replay of the key.
    run(&pool, move |tx| {
        tx.execute(
            "UPDATE organizers.memberships SET revoked_at = now() WHERE organizer_id::text = $1",
            &[&org_company],
        )?;
        assert_eq!(contexts(tx, ALPHA)?.len(), 1);
        refused(application(
            tx,
            ALPHA,
            org_company,
            alpha_company,
            Access::Read,
        ));
        refused(start(tx, ALPHA, "alpha-2", Kind::Organization));
        application(tx, ALPHA, org_personal, alpha_personal, Access::Read)?;
        Ok(())
    })
    .await
    .unwrap();

    // Row audit records who started each draft and the migration's own rows.
    assert!(
        count(
            &pool,
            "SELECT count(*) FROM audit.audit_logs
             WHERE target_type = 'organizers.applications' AND action = 'insert'
               AND actor_id IN ('a2100000-0000-4000-8000-000000000001', 'legacy-beta')
               AND reason = 'organizer_draft_start'"
        )
        .await
            >= 3
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.legacy_profiles").await,
        profiles
    );
    // Becoming an organizer owner leaves the buyer account itself untouched.
    assert_eq!(text(&pool, ACCOUNTS_FINGERPRINT).await, accounts_before);
    assert_eq!(apply(&pool, modules()).await, 0);
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}
