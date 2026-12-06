use kemxtri_api::authorization::{TenantAction, require_tenant_permission};
use kemxtri_organizer::tenant::AssignmentTarget;
use kemxtri_postgres::{Pool, Tx, error::CommandError, run};

const A: &str = "a1000000-0000-4000-8000-000000000001";
const B: &str = "b2000000-0000-4000-8000-000000000001";
const ACTIVITY_A: &str = "a1000000-0000-4000-8000-000000000004";
const ACTIVITY_B: &str = "b2000000-0000-4000-8000-000000000004";
const OTHER_ACTIVITY_A: &str = "a1000000-0000-4000-8000-000000000005";
const ASSIGNMENT: &str = "a1000000-0000-4000-8000-000000000006";
const COUNTER_ASSIGNMENT: &str = "a1000000-0000-4000-8000-000000000007";

fn check(tx: &Tx<'_>, account: &str, selected: &str, action: TenantAction<'_>, allowed: bool) {
    let result = require_tenant_permission(tx, account, selected, action);
    if allowed {
        assert!(result.is_ok(), "{result:?}");
    } else {
        assert!(
            matches!(result, Err(CommandError::Forbidden { .. })),
            "{result:?}"
        );
    }
}

fn scan(assignment: &str, activity: &str, scope: &str, point: &str) -> TenantAction<'static> {
    TenantAction::ScanGate(AssignmentTarget {
        organizer_id: A.into(),
        activity_id: activity.into(),
        assignment_id: assignment.into(),
        scope: scope.into(),
        point_ref: point.into(),
    })
}

#[tokio::test]
#[ignore = "requires an empty disposable PostgreSQL 17 database"]
async fn tenant_permissions_follow_current_grants_and_exact_scope() {
    use TenantAction::*;

    let pool = tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F01_07_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap();
    let result = run(&pool, |tx| {
        tx.batch("CREATE SCHEMA accounts")?;
        tx.batch(include_str!("../src/auth/schema.sql"))?;
        tx.batch(include_str!("../../migrations/202612050001_hub_data.sql"))?;
        tx.batch(include_str!("fixtures/f01_07_tenant_grants.sql"))?;

        let owner = "owner-fixture";
        let officer = "gate-fixture";
        for organizer_id in [A, B] {
            check(tx, owner, organizer_id, CreateActivity { organizer_id }, true);
        }
        let invalid_organizer = "invalid-organizer";
        check(
            tx,
            owner,
            invalid_organizer,
            CreateActivity { organizer_id: invalid_organizer },
            false,
        );
        for (selected, organizer_id, activity_id, allowed) in [
            (A, A, ACTIVITY_A, true),
            (B, B, ACTIVITY_B, false),
            (A, B, ACTIVITY_B, false),
            (A, A, ACTIVITY_B, false),
            (A, A, "", false),
            (A, A, "invalid-activity", false),
        ] {
            check(tx, owner, selected, PublishActivity { organizer_id, activity_id }, allowed);
        }
        check(tx, owner, A, ChangePayoutBank { organizer_id: A }, true);
        check(tx, owner, B, ChangePayoutBank { organizer_id: B }, false);
        for (activity_id, allowed) in [(ACTIVITY_A, true), (ACTIVITY_B, false)] {
            check(tx, owner, A, RequestPayout { organizer_id: A, activity_id }, allowed);
        }
        check(tx, "legacy-fixture", A, CreateActivity { organizer_id: A }, false);

        let exact_gate = || scan(ASSIGNMENT, ACTIVITY_A, "gate", "gate-a");
        check(tx, officer, A, exact_gate(), true);
        check(tx, officer, B, exact_gate(), false);
        check(tx, owner, A, exact_gate(), false);
        for action in [
            scan(ASSIGNMENT, OTHER_ACTIVITY_A, "gate", "gate-a"),
            scan(ASSIGNMENT, ACTIVITY_A, "gate", "gate-b"),
            scan(COUNTER_ASSIGNMENT, ACTIVITY_A, "counter", "gate-a"),
            scan("", ACTIVITY_A, "gate", "gate-a"),
            scan("invalid-assignment", ACTIVITY_A, "gate", "gate-a"),
        ] {
            check(tx, officer, A, action, false);
        }
        tx.execute("UPDATE accounts.users SET disabled = true WHERE id = $1", &[&officer])?;
        check(tx, officer, A, exact_gate(), false);
        tx.execute("UPDATE accounts.users SET disabled = false WHERE id = $1", &[&officer])?;
        tx.execute("UPDATE organizers.assignments SET revoked_at = now() WHERE id::text = $1", &[&ASSIGNMENT])?;
        check(tx, officer, A, exact_gate(), false);

        tx.execute("DELETE FROM organizers.membership_permissions WHERE permission = 'organizers.bank.change'", &[])?;
        check(tx, owner, A, ChangePayoutBank { organizer_id: A }, false);
        tx.execute("UPDATE organizers.memberships SET revoked_at = now() WHERE organizer_id::text = $1", &[&A])?;
        check(tx, owner, A, CreateActivity { organizer_id: A }, false);
        check(tx, owner, B, CreateActivity { organizer_id: B }, true);
        Ok(())
    })
    .await;
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
    result.unwrap();
}
