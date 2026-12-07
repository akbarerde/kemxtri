use kemxtri_api::{auth, services};
use kemxtri_organizer::tenant::{
    AssignmentTarget, TenantScope, assignment_is_revoked, revoke_assignment,
};
use kemxtri_postgres::{
    AppliedMigration, Audit, DbError, ModuleMigrations, Pool, SYSTEM_MIGRATIONS,
    error::CommandError, migrate, run,
};

const ACTOR_A: &str = "a1000000-0000-4000-8000-000000000001";
const ACTOR_B: &str = "legacy-user-b";
const ORG_A: &str = "a1000000-0000-4000-8000-000000000002";
const ORG_B: &str = "b2000000-0000-4000-8000-000000000002";
const ACTIVITY_A: &str = "a1000000-0000-4000-8000-000000000003";
const ACTIVITY_OTHER: &str = "a1000000-0000-4000-8000-000000000004";
const ASSIGNMENT: &str = "a1000000-0000-4000-8000-000000000005";
const ACTIVITY_B: &str = "b2000000-0000-4000-8000-000000000003";
const ASSIGNMENT_B: &str = "b2000000-0000-4000-8000-000000000005";
const ASSIGNMENT_OTHER_ACTIVITY: &str = "a1000000-0000-4000-8000-000000000007";
const ASSIGNMENT_OTHER_POINT: &str = "a1000000-0000-4000-8000-000000000008";

async fn pool() -> Pool {
    tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F01_03_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap()
}

fn modules() -> Vec<ModuleMigrations> {
    let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
    // This fixture exercises the Hub migration boundary before the catalog.
    modules.extend(
        services::migrations()
            .into_iter()
            .take_while(|m| m.module != "catalog"),
    );
    modules
}

async fn apply(
    pool: &Pool,
    modules: Vec<ModuleMigrations>,
) -> Result<Vec<AppliedMigration>, DbError> {
    let pool = pool.clone();
    tokio::task::spawn_blocking(move || migrate(&pool, &modules))
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL 17 database"]
async fn prepare_legacy_copy() {
    let pool = pool().await;
    let mut modules = modules();
    modules[0].steps = &SYSTEM_MIGRATIONS.steps[..1];
    modules.truncate(
        modules
            .iter()
            .position(|module| module.module == "hub_data")
            .unwrap(),
    );
    let studio = modules
        .iter_mut()
        .find(|module| module.module == "studio")
        .unwrap();
    studio.steps = &studio.steps[..6];
    apply(&pool, modules).await.unwrap();
    run(&pool, |tx| {
        tx.batch(include_str!("fixtures/f01_03_legacy.sql"))?;
        Ok(())
    })
    .await
    .unwrap();
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "requires a restored copy of prepare_legacy_copy on PostgreSQL 17"]
async fn upgrade_legacy_copy() {
    let pool = pool().await;
    let before = legacy_fingerprint(&pool).await;
    let applied = apply(&pool, modules()).await.unwrap();
    assert_eq!(
        applied
            .iter()
            .map(|step| (step.module.as_str(), step.version))
            .collect::<Vec<_>>(),
        [
            ("system", 2),
            ("system", 3),
            ("studio", 7),
            ("studio", 8),
            ("hub_data", 1),
            ("organizer_onboarding", 1),
            ("organizer_onboarding", 2),
            ("organizer_onboarding", 3),
            ("organizer_onboarding", 4),
            ("activities", 1)
        ]
    );
    assert_eq!(before, legacy_fingerprint(&pool).await);
    assert!(apply(&pool, modules()).await.unwrap().is_empty());

    run(&pool, |tx| {
        let row = tx.query_one(
            "SELECT
                (SELECT count(*) FROM identity.users),
                (SELECT count(*) FROM organizers.legacy_profile_refs p
                  JOIN identity.users u ON u.id = p.user_id
                  WHERE updated_at = '2025-12-01 00:00:00.123+00'),
                (SELECT count(*) FROM identity.users WHERE legacy_user_id = id::text),
                (SELECT count(*) FROM catalog.legacy_price_tables),
                (SELECT count(*) FROM commerce.legacy_erp_orders o
                   JOIN wristbands.legacy_studio_projects p ON p.sales_order_id = o.id AND o.project_id = p.id
                   JOIN wristbands.legacy_studio_wristbands w ON w.project_id = p.id
                   WHERE o.total_sen = 9007199254740998),
                (SELECT count(*) FROM system.legacy_tenant_reviews WHERE reason = 'missing_sales_order'),
                (SELECT count(*) FROM system.legacy_tenant_reviews WHERE source = 'studio.issued_codes'),
                (SELECT count(*) FROM organizers.memberships),
                (SELECT sum(debit_sen)::bigint FROM payments.legacy_ledger_lines),
                (SELECT sum(credit_sen)::bigint FROM payments.legacy_ledger_lines),
                (SELECT count(*) FROM organizers.legacy_profiles b
                  JOIN organizer.profiles p ON p.user_id = b.legacy_user_id
                  WHERE to_jsonb(b) - 'legacy_user_id' = to_jsonb(p) - 'user_id')",
            &[],
        )?;
        for (index, count) in [2_i64, 2, 1, 1, 1, 1, 3, 0, 9007199254740993, 9007199254740993, 2]
            .into_iter()
            .enumerate()
        {
            assert_eq!(row.get::<_, i64>(index), count, "projection check {index}");
        }
        Ok(())
    })
    .await
    .unwrap();
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

async fn legacy_fingerprint(pool: &Pool) -> String {
    run(pool, |tx| {
        Ok(tx.query_one(
            "SELECT jsonb_build_array(
                (SELECT jsonb_agg(to_jsonb(m) ORDER BY module, version) FROM public.schema_migrations m
                 WHERE module NOT IN ('hub_data', 'organizer_onboarding', 'activities') AND (module, version) NOT IN
                     (('studio', 7), ('studio', 8), ('system', 2), ('system', 3))),
                (SELECT jsonb_agg(to_jsonb(i) - 'request_fingerprint' - 'scope' - 'result_expired' - 'replay_projects'
                                  ORDER BY user_id, key) FROM system.idempotency i),
                (SELECT jsonb_agg(to_jsonb(u) ORDER BY id) FROM accounts.users u),
                (SELECT jsonb_agg(to_jsonb(s) ORDER BY token_hash) FROM accounts.sessions s),
                (SELECT jsonb_agg(to_jsonb(p) ORDER BY user_id) FROM organizer.profiles p),
                (SELECT jsonb_agg(to_jsonb(o) ORDER BY id) FROM sales.orders o),
                (SELECT jsonb_agg(to_jsonb(p) ORDER BY id) FROM studio.projects p),
                (SELECT jsonb_agg(to_jsonb(w) - 'retirement_scope' ORDER BY id) FROM studio.wristbands w),
                (SELECT jsonb_agg(to_jsonb(b) ORDER BY project_id, version) FROM studio.bundles b),
                (SELECT jsonb_agg(to_jsonb(c) - 'audit_ref' ORDER BY code) FROM studio.issued_codes c),
                (SELECT jsonb_agg(to_jsonb(j) ORDER BY entry_id, position) FROM finance.entry_lines j)
            )::text",
            &[],
        )?
        .try_get(0)?)
    })
    .await
    .unwrap()
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL 17 database"]
async fn empty_tenants_and_rollback() {
    let pool = pool().await;
    let applied = apply(&pool, modules()).await.unwrap();
    assert!(
        applied
            .iter()
            .any(|step| step.module == "organizer_onboarding" && step.version == 1)
    );
    run(&pool, |tx| {
        let row = tx.query_one(
            "SELECT count(*) FROM pg_namespace WHERE nspname IN (
               'identity', 'organizers', 'activities', 'catalog', 'commerce',
               'wristbands', 'ticketing', 'pos', 'redemption', 'access', 'payments',
               'fulfillment', 'notifications', 'reporting', 'audit', 'system'
             )",
            &[],
        )?;
        assert_eq!(row.get::<_, i64>(0), 16);
        Ok(())
    })
    .await
    .unwrap();

    let mut broken = modules();
    broken[0].steps = &[
        (1, ""),
        (2, ""),
        (3, ""),
        (4, "CREATE TABLE system.rolled_back (id int)"),
    ];
    broken
        .iter_mut()
        .find(|module| module.module == "hub_data")
        .unwrap()
        .steps = &[
        (1, ""),
        (
            2,
            "CREATE TABLE identity.rolled_back (id int); SELECT 1 / 0;",
        ),
    ];
    assert!(apply(&pool, broken).await.is_err());
    run(&pool, |tx| {
        let row = tx.query_one(
            "SELECT to_regclass('system.rolled_back') IS NULL AND to_regclass('identity.rolled_back') IS NULL AND NOT EXISTS (
                 SELECT FROM public.schema_migrations WHERE (module, version) IN (('system', 4), ('hub_data', 2))
             )",
            &[],
        )?;
        assert!(row.get::<_, bool>(0));
        Ok(())
    })
    .await
    .unwrap();
    assert!(apply(&pool, modules()).await.unwrap().is_empty());

    run(&pool, |tx| {
        tx.batch(include_str!("fixtures/f01_03_legacy.sql"))?;
        tx.batch(
            "INSERT INTO organizers.organizers (id)
             VALUES ('a1000000-0000-4000-8000-000000000002'), ('b2000000-0000-4000-8000-000000000002');
             INSERT INTO organizers.memberships (id, organizer_id, user_id)
             SELECT seed.id::uuid, seed.organizer_id::uuid, u.id
             FROM (VALUES
                ('a1000000-0000-4000-8000-000000000006', 'a1000000-0000-4000-8000-000000000002',
                 'a1000000-0000-4000-8000-000000000001'),
                ('b2000000-0000-4000-8000-000000000006', 'b2000000-0000-4000-8000-000000000002',
                 'legacy-user-b')
             ) seed(id, organizer_id, user_id)
             JOIN identity.user_refs u ON u.legacy_user_id = seed.user_id;
             INSERT INTO activities.activities (id, organizer_id) VALUES
               ('a1000000-0000-4000-8000-000000000003', 'a1000000-0000-4000-8000-000000000002'),
               ('a1000000-0000-4000-8000-000000000004', 'a1000000-0000-4000-8000-000000000002'),
               ('b2000000-0000-4000-8000-000000000003', 'b2000000-0000-4000-8000-000000000002');
             INSERT INTO organizers.assignments (id, organizer_id, activity_id, membership_id, scope, point_ref)
             VALUES
                ('a1000000-0000-4000-8000-000000000005', 'a1000000-0000-4000-8000-000000000002',
                 'a1000000-0000-4000-8000-000000000003', 'a1000000-0000-4000-8000-000000000006', 'counter', 'A'),
                ('a1000000-0000-4000-8000-000000000007', 'a1000000-0000-4000-8000-000000000002',
                 'a1000000-0000-4000-8000-000000000004', 'a1000000-0000-4000-8000-000000000006', 'counter', 'A'),
                ('a1000000-0000-4000-8000-000000000008', 'a1000000-0000-4000-8000-000000000002',
                 'a1000000-0000-4000-8000-000000000003', 'a1000000-0000-4000-8000-000000000006', 'counter', 'B'),
                ('b2000000-0000-4000-8000-000000000005', 'b2000000-0000-4000-8000-000000000002',
                 'b2000000-0000-4000-8000-000000000003', 'b2000000-0000-4000-8000-000000000006', 'counter', 'A');
             INSERT INTO organizers.membership_permissions
             SELECT id, permission FROM organizers.memberships
             CROSS JOIN (VALUES ('assignments.read'), ('assignments.revoke')) p(permission);
             INSERT INTO organizers.assignment_permissions
             SELECT id, permission FROM organizers.assignments
             CROSS JOIN (VALUES ('assignments.read'), ('assignments.revoke')) p(permission);
             CREATE TABLE activities.fixture_operations (
                 id text PRIMARY KEY, organizer_id uuid NOT NULL, activity_id uuid NOT NULL,
                 FOREIGN KEY (organizer_id, activity_id) REFERENCES activities.activities (organizer_id, id)
             );
             CREATE TRIGGER core_row_audit AFTER INSERT ON activities.fixture_operations
                 FOR EACH ROW EXECUTE FUNCTION audit.record_row_change('id');",
        )?;
        let invalid = tx.atomically("cross_tenant_assignment", || {
            tx.batch(
                "UPDATE organizers.assignments SET organizer_id = 'b2000000-0000-4000-8000-000000000002'",
            )
        });
        assert!(kemxtri_postgres::is_foreign_key_violation(&invalid.unwrap_err()));
        Ok(())
    })
    .await
    .unwrap();

    let a = target(ORG_A, ACTIVITY_A, ASSIGNMENT, "A");
    let b = target(ORG_B, ACTIVITY_B, ASSIGNMENT_B, "A");
    let activity_scope = TenantScope::Activity {
        organizer_id: ORG_A.into(),
        activity_id: ACTIVITY_A.into(),
    };
    let assignment_scope = TenantScope::Assignment(a.clone());
    let org_a = TenantScope::Organizer {
        organizer_id: ORG_A.into(),
    };
    let org_b = TenantScope::Organizer {
        organizer_id: ORG_B.into(),
    };

    for (actor, scope, target) in [
        (ACTOR_A, org_a.clone(), a.clone()),
        (ACTOR_A, activity_scope.clone(), a.clone()),
        (ACTOR_A, assignment_scope.clone(), a.clone()),
        (ACTOR_B, org_b.clone(), b.clone()),
    ] {
        assert_eq!(
            assignment_is_revoked(&pool, audit(actor), scope, target)
                .await
                .unwrap(),
            Some(false)
        );
    }
    let other_activity = target(ORG_A, ACTIVITY_OTHER, ASSIGNMENT_OTHER_ACTIVITY, "A");
    let other_point = target(ORG_A, ACTIVITY_A, ASSIGNMENT_OTHER_POINT, "B");
    for (actor, scope, target) in [
        (ACTOR_A, org_a.clone(), b.clone()),
        (ACTOR_B, org_a.clone(), a.clone()),
        (ACTOR_A, activity_scope, other_activity.clone()),
        (ACTOR_A, assignment_scope.clone(), other_point.clone()),
    ] {
        assert_denied(&pool, actor, scope, target).await;
    }
    // Both revocations must reach the permission query while a third
    // transaction holds a conflicting row lock.
    let (locked, lock_ready) = tokio::sync::oneshot::channel();
    let (release, wait_release) = tokio::sync::oneshot::channel();
    let holder_pool = pool.clone();
    let holder = tokio::spawn(async move {
        run(&holder_pool, move |tx| {
            tx.query_one(
                "SELECT id::text FROM organizers.assignments WHERE id = $1::text::uuid FOR SHARE",
                &[&ASSIGNMENT],
            )?;
            locked.send(()).unwrap();
            wait_release.blocking_recv().unwrap();
            Ok(())
        })
        .await
    });
    lock_ready.await.unwrap();
    let (first, second, overlapped) = tokio::join!(
        revoke_assignment(&pool, audit(ACTOR_A), assignment_scope.clone(), a.clone()),
        revoke_assignment(&pool, audit(ACTOR_A), assignment_scope.clone(), a.clone()),
        async {
            let overlapped = wait_for_revocation_checks(&pool).await;
            release.send(()).unwrap();
            overlapped
        }
    );
    holder.await.unwrap().unwrap();
    assert!(
        overlapped,
        "both revocations must wait during the permission check"
    );
    assert!(matches!(
        (first, second),
        (Ok(true), Err(CommandError::Forbidden { .. }))
            | (Err(CommandError::Forbidden { .. }), Ok(true))
    ));
    assert!(
        !revoke_assignment(&pool, audit(ACTOR_A), org_a.clone(), a.clone())
            .await
            .unwrap()
    );
    assert_eq!(
        assignment_is_revoked(&pool, audit(ACTOR_A), org_a.clone(), a.clone())
            .await
            .unwrap(),
        Some(true)
    );
    for target in [other_activity, other_point] {
        assert_eq!(
            assignment_is_revoked(&pool, audit(ACTOR_A), org_a.clone(), target)
                .await
                .unwrap(),
            Some(false)
        );
    }
    assert_eq!(
        assignment_is_revoked(&pool, audit(ACTOR_B), org_b, b)
            .await
            .unwrap(),
        Some(false)
    );

    let failed = write_fixture(&pool, true).await;
    assert!(matches!(failed, Err(CommandError::Database { .. })));
    run(&pool, |tx| {
        assert!(
            tx.query_one(
                "SELECT NOT EXISTS (SELECT FROM activities.fixture_operations)
                 AND NOT EXISTS (SELECT FROM audit.audit_logs WHERE target_type = 'activities.fixture_operations')",
                &[]
            )?
            .get::<_, bool>(0)
        );
        Ok(())
    })
    .await
    .unwrap();
    write_fixture(&pool, false).await.unwrap();
    write_fixture(&pool, false).await.unwrap();

    run(&pool, |tx| {

        let row = tx.query_one(
            "SELECT
                (SELECT count(*) FROM activities.fixture_operations),
                (SELECT count(*) FROM audit.audit_logs WHERE actor_id = $1 AND target_type = 'assignment'
                   AND action = 'assignments.revoke' AND reason = 'assignment_revocation' AND outcome = 'succeeded'
                   AND occurred_at <= clock_timestamp()
                   AND target_ref ->> 'assignment_id' = $2),
                (SELECT count(*) FROM audit.audit_logs WHERE outcome = 'denied'),
                (SELECT count(*) FROM audit.audit_logs WHERE actor_id = $1
                   AND target_type = 'activities.fixture_operations' AND action = 'insert'
                   AND reason = 'fixture' AND outcome = 'succeeded'
                   AND target_ref ->> 'id' = 'operation-a'),
                (SELECT count(*) FROM audit.audit_logs WHERE actor_id = $1
                   AND target_type = 'organizers.assignments' AND action = 'update'
                   AND reason = 'assignment_revocation' AND target_ref ->> 'id' = $2)",
            &[&ACTOR_A, &ASSIGNMENT],
        )?;
        for (index, count) in [1_i64, 2, 9, 1, 1].into_iter().enumerate() {
            assert_eq!(row.get::<_, i64>(index), count, "audit check {index}");
        }
        let nested = tx.atomically("fixture", || {
            tx.after_commit(|| panic!("rolled back callback ran"));
            tx.batch("SELECT 1 / 0")
        });
        assert!(nested.is_err());
        Ok(())
    })
    .await
    .unwrap();
    assert_denied(&pool, ACTOR_A, assignment_scope, a).await;
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

fn audit(actor: &str) -> Audit {
    Audit::new(actor, 0)
}

async fn wait_for_revocation_checks(pool: &Pool) -> bool {
    use std::time::Duration;

    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let waiting = run(pool, |tx| {
                Ok(tx
                    .query_one(
                        "SELECT count(*) = 2 FROM pg_stat_activity
                     WHERE datname = current_database() AND wait_event_type = 'Lock'
                       AND query LIKE 'WITH requested AS (%'",
                        &[],
                    )?
                    .try_get::<_, bool>(0)?)
            })
            .await;
            if matches!(waiting, Ok(true)) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .is_ok()
}

fn target(
    organizer_id: &str,
    activity_id: &str,
    assignment_id: &str,
    point_ref: &str,
) -> AssignmentTarget {
    AssignmentTarget {
        organizer_id: organizer_id.into(),
        activity_id: activity_id.into(),
        assignment_id: assignment_id.into(),
        scope: "counter".into(),
        point_ref: point_ref.into(),
    }
}

async fn assert_denied(pool: &Pool, actor: &str, scope: TenantScope, target: AssignmentTarget) {
    assert!(matches!(
        assignment_is_revoked(pool, audit(actor), scope.clone(), target.clone()).await,
        Err(CommandError::Forbidden { .. })
    ));
    assert!(matches!(
        revoke_assignment(pool, audit(actor), scope, target).await,
        Err(CommandError::Forbidden { .. })
    ));
}

async fn write_fixture(pool: &Pool, fail: bool) -> Result<(), CommandError> {
    run(pool, move |tx| {
        audit(ACTOR_A).set_context(tx, "fixture")?;
        tx.execute(
            "INSERT INTO activities.fixture_operations VALUES ('operation-a', $1::text::uuid, $2::text::uuid)
             ON CONFLICT DO NOTHING",
            &[&ORG_A, &ACTIVITY_A],
        )?;
        if fail {
            tx.batch("SELECT 1 / 0")?;
        }
        Ok(())
    })
    .await
}
