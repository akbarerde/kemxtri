//! F02-03 acceptance on a disposable PostgreSQL 17 database with synthetic data.
//!
//! Needs `KEMXTRI_F02_03_DATABASE_URL`. The HTTP part also reads the Core settings from
//! the environment (`DATABASE_URL` for the same database, `DATA_DIR`).
//!
//! Drives the verification queue: grants, assignment, the proof read gate, decisions and
//! their replays, deadlines for submissions outside service hours and for a correction,
//! the overdue alert, and the result mail queued with the decision.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use kemxtri_api::{
    access::store as access,
    auth::{policy::SessionApp, store as sessions},
    config::Config,
    maintenance,
    notifications::{self, Route},
    organizer::{self, review_due_ms},
    resend::HttpTransport,
};
use kemxtri_kernel::work_calendar::PilotWorkCalendar;
use kemxtri_organizer::application_form::{self, DocumentKind, Edit, Fields};
use kemxtri_organizer::onboarding::{Kind, start_draft};
use kemxtri_organizer::verification_queue::{self as queue, Outcome};
use kemxtri_postgres::{Audit, ModuleMigrations, Pool, Tx, error::CommandError, migrate, run};
use serde_json::{Value, json};
use std::time::SystemTime;
use time::{Date, Month, UtcOffset};
use tower::ServiceExt;

const ALPHA: &str = "a2100000-0000-4000-8000-000000000001";
const BETA: &str = "legacy-beta";
const PNG: &[u8] =
    include_bytes!("../../../../tests/contract/fixtures/f01-10/onboarding-pixel.png");

async fn pool() -> Pool {
    tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F02_03_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap()
}

fn modules() -> Vec<ModuleMigrations> {
    maintenance::migrations()
}

async fn apply(pool: &Pool, modules: Vec<ModuleMigrations>) {
    let pool = pool.clone();
    tokio::task::spawn_blocking(move || migrate(&pool, &modules))
        .await
        .unwrap()
        .unwrap();
}

fn keep(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

async fn count(pool: &Pool, sql: &'static str) -> i64 {
    run(pool, move |tx| Ok(tx.query_one(sql, &[])?.get::<_, i64>(0)))
        .await
        .unwrap()
}

fn refused<T: std::fmt::Debug>(result: Result<T, CommandError>) {
    assert!(
        matches!(result, Err(CommandError::Forbidden { .. })),
        "{result:?}"
    );
}

fn conflict<T: std::fmt::Debug>(result: Result<T, CommandError>) {
    assert!(
        matches!(result, Err(CommandError::Conflict { .. })),
        "{result:?}"
    );
}

fn invalid<T: std::fmt::Debug>(result: Result<T, CommandError>, field: &str) {
    match result {
        Err(CommandError::Validation { field: got, .. }) => assert_eq!(got, field),
        other => panic!("expected validation of {field}, got {other:?}"),
    }
}

/// July 2026, WIB.
fn at(day: u8, hour: u8, minute: u8) -> i64 {
    Date::from_calendar_date(2026, Month::July, day)
        .unwrap()
        .with_hms(hour, minute, 0)
        .unwrap()
        .assume_offset(UtcOffset::from_hms(7, 0, 0).unwrap())
        .unix_timestamp()
        * 1000
}

fn personal() -> Fields {
    Fields {
        name: "Fixture Person".into(),
        email: "person@example.invalid".into(),
        address: "Jalan Fixture 1".into(),
        city: "Fixture City".into(),
        postal_code: "00001".into(),
        identity_type: "KTP".into(),
        identity_number: "0000000000000001".into(),
        tax_id: "00.000.000.0-000.123".into(),
        bank_name: "Fixture Bank".into(),
        account_number: "0000-0000-4567".into(),
        ..Fields::default()
    }
}

fn edit(expected: i64, fields: &Fields) -> Edit<'_> {
    Edit {
        expected,
        fields,
        access_granted: true,
        profile_version: Some(7),
    }
}

fn upload(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    application: &str,
    kind: DocumentKind,
) -> Result<application_form::DocumentReceipt, CommandError> {
    application_form::store_document(
        tx,
        &Audit::new(account, 0),
        organizer,
        application,
        kind,
        "image/png",
        PNG,
    )
}

/// Fills a Personal application, attaches its three proofs and submits it at `at_ms`.
fn complete(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    application: &str,
    at_ms: i64,
) -> Result<application_form::Form, CommandError> {
    let version = application_form::read(tx, account, organizer, Some(application))?.version;
    application_form::save(
        tx,
        &Audit::new(account, 0),
        organizer,
        application,
        edit(version, &personal()),
    )?;
    for kind in [
        DocumentKind::Identity,
        DocumentKind::Bank,
        DocumentKind::Tax,
    ] {
        upload(tx, account, organizer, application, kind)?;
    }
    resubmit(tx, account, organizer, application, at_ms)
}

fn resubmit(
    tx: &Tx<'_>,
    account: &str,
    organizer: &str,
    application: &str,
    at_ms: i64,
) -> Result<application_form::Form, CommandError> {
    let calendar = PilotWorkCalendar::new([]);
    application_form::submit(
        tx,
        &Audit::new(account, at_ms),
        organizer,
        application,
        at_ms,
        |at| review_due_ms(&calendar, at),
    )
}

fn staff(tx: &Tx<'_>, id: &str) {
    tx.execute(
        "INSERT INTO accounts.users (id, email, name, verified, kind, role)
         VALUES ($1, $2, $3, true, 'internal', 'staff')",
        &[
            &id,
            &format!("{id}@example.invalid"),
            &format!("Fixture {id}"),
        ],
    )
    .unwrap();
}

fn grant(tx: &Tx<'_>, account: &str, permission: &str) {
    assert!(access::grant_platform(tx, account, permission, "officer-1", "case-f0203").unwrap());
}

#[tokio::test]
#[ignore = "requires an empty disposable PostgreSQL 17 database"]
async fn the_queue_assigns_reviewers_gates_proofs_and_records_decisions() {
    let pool = pool().await;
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
    apply(&pool, modules()).await;

    let (p_org, p_app, b_org, b_app) = run(&pool, move |tx| {
        for id in [
            "officer-1",
            "lead-1",
            "rev-1",
            "rev-2",
            "dual-1",
            "plain-1",
            "lead-rev",
        ] {
            staff(tx, id);
        }
        grant(tx, "lead-1", queue::ASSIGN);
        grant(tx, "lead-rev", queue::ASSIGN);
        grant(tx, "lead-rev", queue::REVIEW);
        for id in ["rev-1", "rev-2", "dual-1"] {
            grant(tx, id, queue::REVIEW);
        }
        let personal = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-p", Kind::Personal)?;
        let beta = start_draft(tx, &Audit::new(BETA, 0), "beta-p", Kind::Personal)?;
        // A reviewer who also belongs to the organizer being reviewed.
        tx.execute(
            "INSERT INTO organizers.memberships (organizer_id, user_id, role)
             SELECT $1::text::uuid, id, 'staff' FROM identity.user_refs
             WHERE legacy_user_id = 'dual-1'",
            &[&personal.organizer_id],
        )?;
        Ok((
            personal.organizer_id,
            personal.application_id,
            beta.organizer_id,
            beta.application_id,
        ))
    })
    .await
    .unwrap();
    let [p_org, p_app, b_org, b_app] = [p_org, p_app, b_org, b_app].map(keep);

    // 1. Grants are the only door. Nothing is visible without one, and a lead who only
    // assigns is not a reviewer.
    run(&pool, move |tx| {
        refused(queue::queue(tx, "plain-1", at(4, 10, 0)));
        refused(queue::queue(tx, ALPHA, at(4, 10, 0)));
        refused(queue::queue(tx, "no-such-account", at(4, 10, 0)));
        assert!(queue::queue(tx, "lead-1", at(4, 10, 0))?.is_empty());
        assert!(queue::queue(tx, "rev-1", at(4, 10, 0))?.is_empty());
        refused(queue::reviewers(tx, "rev-1"));
        Ok(())
    })
    .await
    .unwrap();

    // 2. A complete Personal application submitted Friday 20:00 WIB, outside service
    // hours, is due Wednesday 20:00 WIB. An incomplete one never reaches the queue.
    let proof_ids = run(&pool, move |tx| {
        let form = complete(tx, ALPHA, p_org, p_app, at(3, 20, 0))?;
        let round = form.submission.expect("round 1");
        assert_eq!(round.round, 1);
        assert_eq!(round.submitted_at, "2026-07-03T20:00:00+07:00");
        assert_eq!(round.review_due_at, "2026-07-08T20:00:00+07:00");
        assert!(round.outcome.is_none() && round.reason.is_none());
        assert_eq!(form.rounds.len(), 1);
        let beta = application_form::read(tx, BETA, b_org, Some(b_app))?;
        assert!(beta.rounds.is_empty());
        Ok(form
            .documents
            .iter()
            .map(|d| d.id.clone())
            .collect::<Vec<_>>())
    })
    .await
    .unwrap();
    let proof_ids: &'static [&'static str] = Box::leak(
        proof_ids
            .into_iter()
            .map(keep)
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    assert_eq!(proof_ids.len(), 3);

    run(&pool, move |tx| {
        let rounds = queue::queue(tx, "lead-1", at(4, 10, 0))?;
        assert_eq!(rounds.len(), 1, "only the submitted application is queued");
        let round = &rounds[0];
        assert_eq!(round.application_id, p_app);
        assert_eq!((round.round, round.state), (1, "awaiting_assignment"));
        assert_eq!(round.application_status, "submitted");
        assert_eq!(round.submitted_at, "2026-07-03T20:00:00+07:00");
        assert_eq!(round.review_due_at, "2026-07-08T20:00:00+07:00");
        assert_eq!(round.review_due_at_ms, at(8, 20, 0));
        assert!(!round.overdue && round.alert_raised_at.is_none());
        assert_eq!(round.masked_tax_id, "****0123");
        assert_eq!(round.masked_account_number, "****4567");
        assert_eq!(round.applicant, "Fixture Person");
        assert!(
            round.proofs.is_empty(),
            "a lead who does not review sees no proofs"
        );
        // The applicant's identity numbers never leave the form.
        let text = serde_json::to_string(&rounds).unwrap();
        assert!(!text.contains("0000000000000001") && !text.contains("0000-0000-4567"));
        // Nobody can read a proof of an unassigned round, whatever they hold.
        for who in ["rev-1", "rev-2", "lead-1", "lead-rev", "plain-1", ALPHA] {
            refused(queue::proof(tx, who, p_app, proof_ids[0], at(4, 10, 0)));
        }
        Ok(())
    })
    .await
    .unwrap();

    // 3. Assignment. Only a lead assigns, only to an active reviewer who is not a member
    // of the applicant's organizer. The same reviewer twice changes nothing.
    run(&pool, move |tx| {
        let lead = Audit::new("lead-1", at(4, 10, 0));
        refused(queue::assign(
            tx,
            &Audit::new("rev-1", 0),
            p_app,
            1,
            "rev-1",
        ));
        refused(queue::assign(
            tx,
            &Audit::new("plain-1", 0),
            p_app,
            1,
            "rev-1",
        ));
        invalid(queue::assign(tx, &lead, p_app, 1, "lead-1"), "reviewer");
        invalid(queue::assign(tx, &lead, p_app, 1, "plain-1"), "reviewer");
        invalid(queue::assign(tx, &lead, p_app, 1, ALPHA), "reviewer");
        invalid(queue::assign(tx, &lead, p_app, 1, "dual-1"), "reviewer");
        assert!(matches!(
            queue::assign(tx, &lead, p_app, 2, "rev-1"),
            Err(CommandError::NotFound { .. })
        ));
        assert!(matches!(
            queue::assign(tx, &lead, "not-a-uuid", 1, "rev-1"),
            Err(CommandError::NotFound { .. })
        ));
        let assigned = queue::assign(tx, &lead, p_app, 1, "rev-1")?;
        assert_eq!(assigned.state, "in_review");
        assert_eq!(assigned.reviewer.as_deref(), Some("Fixture rev-1"));
        assert!(!assigned.assigned_to_me, "the lead is not the reviewer");
        assert_eq!(assigned.application_status, "under_review");
        let again = queue::assign(tx, &lead, p_app, 1, "rev-1")?;
        assert_eq!(again, assigned);
        // A lead who also reviews may take the round herself, and hand it back.
        let swapped = queue::assign(tx, &lead, p_app, 1, "lead-rev")?;
        assert_eq!(swapped.reviewer.as_deref(), Some("Fixture lead-rev"));
        queue::assign(tx, &lead, p_app, 1, "rev-1")?;
        let names: Vec<_> = queue::reviewers(tx, "lead-1")?
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(names, ["dual-1", "lead-rev", "rev-1", "rev-2"]);
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.round_assignments WHERE reviewer = 'rev-1'"
        )
        .await,
        1
    );

    // 4. The assigned reviewer sees the round with its proofs and reads them. The read is
    // logged without bytes. Everyone else is refused with the same answer.
    run(&pool, move |tx| {
        let mine = queue::queue(tx, "rev-1", at(4, 10, 0))?;
        assert_eq!(mine.len(), 1);
        assert!(mine[0].assigned_to_me);
        assert_eq!(
            mine[0]
                .proofs
                .iter()
                .map(|p| p.kind.as_str())
                .collect::<Vec<_>>(),
            ["bank", "identity", "tax"]
        );
        assert!(queue::queue(tx, "rev-2", at(4, 10, 0))?.is_empty());
        let (kind, media, bytes) =
            queue::proof(tx, "rev-1", p_app, &mine[0].proofs[0].id, at(4, 10, 5))?;
        assert_eq!((kind.as_str(), media.as_str()), ("bank", "image/png"));
        assert_eq!(bytes, PNG);
        for who in ["rev-2", "lead-1", "lead-rev", "plain-1", "dual-1", ALPHA] {
            refused(queue::proof(
                tx,
                who,
                p_app,
                &mine[0].proofs[0].id,
                at(4, 10, 6),
            ));
        }
        refused(queue::proof(
            tx,
            "rev-1",
            p_app,
            "00000000-0000-4000-8000-000000000000",
            0,
        ));
        refused(queue::proof(tx, "rev-1", p_app, "not-a-uuid", 0));
        // The same id under another application is refused too.
        refused(queue::proof(tx, "rev-1", b_app, &mine[0].proofs[0].id, 0));
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.review_document_reads WHERE read_by = 'rev-1'"
        )
        .await,
        1,
        "one logged read, refusals leave none"
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM audit.audit_logs
             WHERE target_type = 'organizers.review_document_reads'
               AND actor_id = 'rev-1' AND reason = 'organizer_proof_read'"
        )
        .await,
        1
    );

    // 5. A reviewer who is not assigned cannot decide, a reason is required, and the
    // decision moves the application. Repeating it is a replay, a different one a conflict.
    run(&pool, move |tx| {
        let decide = |who: &str, outcome, reason: &str| {
            queue::decide(
                tx,
                &Audit::new(who, at(6, 11, 0)),
                p_app,
                1,
                outcome,
                reason,
            )
        };
        refused(decide("rev-2", Outcome::Approved, "Looks fine"));
        refused(decide("lead-1", Outcome::Approved, "Looks fine"));
        refused(decide("plain-1", Outcome::Approved, "Looks fine"));
        invalid(decide("rev-1", Outcome::Approved, "   "), "reason");
        invalid(
            decide("rev-1", Outcome::Approved, &"x".repeat(1001)),
            "reason",
        );
        let decided = decide(
            "rev-1",
            Outcome::RevisionRequired,
            "  Bank proof is not in the applicant's name.  ",
        )?;
        assert!(!decided.replayed);
        assert_eq!(decided.owner_account.as_deref(), Some(ALPHA));
        assert_eq!(decided.round.state, "decided");
        assert_eq!(decided.round.outcome.as_deref(), Some("revision_required"));
        assert_eq!(
            decided.round.reason.as_deref(),
            Some("Bank proof is not in the applicant's name.")
        );
        assert_eq!(
            decided.round.decided_at.as_deref(),
            Some("2026-07-06T11:00:00+07:00")
        );
        assert_eq!(decided.round.application_status, "revision_required");
        assert!(!decided.round.overdue);
        let replay = decide(
            "rev-1",
            Outcome::RevisionRequired,
            "Bank proof is not in the applicant's name.",
        )?;
        assert!(replay.replayed);
        assert_eq!(replay.round, decided.round);
        conflict(decide(
            "rev-1",
            Outcome::Approved,
            "Bank proof is not in the applicant's name.",
        ));
        conflict(decide("rev-1", Outcome::RevisionRequired, "Another reason"));
        // A decided round keeps its reviewer.
        conflict(queue::assign(
            tx,
            &Audit::new("lead-1", 0),
            p_app,
            1,
            "rev-2",
        ));
        Ok(())
    })
    .await
    .unwrap();

    // 6. The applicant reads the result and its reason, and the round stays on record.
    run(&pool, move |tx| {
        let form = application_form::read(tx, ALPHA, p_org, Some(p_app))?;
        assert_eq!(form.status, "revision_required");
        assert!(form.editable);
        let round = &form.rounds[0];
        assert_eq!(round.outcome.as_deref(), Some("revision_required"));
        assert_eq!(
            round.reason.as_deref(),
            Some("Bank proof is not in the applicant's name.")
        );
        assert_eq!(form.submission.as_ref(), Some(round));
        Ok(())
    })
    .await
    .unwrap();
    assert!(
        count(
            &pool,
            "SELECT count(*) FROM audit.audit_logs
             WHERE target_type = 'organizers.application_decisions' AND actor_id = 'rev-1'
               AND reason = 'organizer_round_decision'"
        )
        .await
            >= 1
    );

    // 7. The correction is a second round, due three business days after it arrived even
    // on a Saturday morning before staff open. Round 1 does not change, a proof added for
    // round 2 is closed to round 1's reviewer, and round 2's proofs are listed.
    let (new_bank, round_two) = run(&pool, move |tx| {
        let bank = upload(tx, ALPHA, p_org, p_app, DocumentKind::Bank)?;
        let before = queue::queue(tx, "rev-1", at(11, 7, 0))?;
        assert!(
            before[0].proofs.iter().all(|p| p.id != bank.id),
            "round 1 does not list a proof uploaded after it"
        );
        refused(queue::proof(tx, "rev-1", p_app, &bank.id, at(11, 7, 0)));
        let form = resubmit(tx, ALPHA, p_org, p_app, at(11, 7, 30))?;
        let round = form.submission.expect("round 2");
        assert_eq!(round.round, 2);
        assert_eq!(round.submitted_at, "2026-07-11T07:30:00+07:00");
        assert_eq!(round.review_due_at, "2026-07-15T07:30:00+07:00");
        assert_eq!(form.rounds.len(), 2);
        assert_eq!(form.rounds[0].outcome.as_deref(), Some("revision_required"));
        assert_eq!(form.rounds[1].outcome, None);
        Ok((bank.id, round.review_due_at))
    })
    .await
    .unwrap();
    let new_bank = keep(new_bank);
    assert_eq!(round_two, "2026-07-15T07:30:00+07:00");
    run(&pool, move |tx| {
        let rounds = queue::queue(tx, "lead-1", at(11, 8, 0))?;
        assert_eq!(rounds.len(), 2);
        // Undecided first, then the decided one.
        assert_eq!(
            (rounds[0].round, rounds[0].state),
            (2, "awaiting_assignment")
        );
        assert_eq!((rounds[1].round, rounds[1].state), (1, "decided"));
        assert_eq!(rounds[0].application_status, "submitted");
        // The reviewer of round 1 does not see round 2, and round 1 is not decidable again.
        let mine = queue::queue(tx, "rev-1", at(11, 8, 0))?;
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].round, 1);
        refused(queue::proof(tx, "rev-1", p_app, new_bank, at(11, 8, 0)));
        // Assign round 2 to the other reviewer, who reads the new bank proof.
        queue::assign(tx, &Audit::new("lead-1", at(11, 8, 0)), p_app, 2, "rev-2")?;
        let (kind, _, _) = queue::proof(tx, "rev-2", p_app, new_bank, at(11, 8, 1))?;
        assert_eq!(kind, "bank");
        let listed = queue::queue(tx, "rev-2", at(11, 8, 1))?;
        assert_eq!(
            listed[0].proofs.len(),
            3,
            "round 2 lists the proofs in force"
        );
        assert!(listed[0].proofs.iter().any(|p| p.id == new_bank));
        Ok(())
    })
    .await
    .unwrap();

    // 8. Overdue: a round with no decision after its deadline gets exactly one alert,
    // and not before the deadline passes.
    run(&pool, move |tx| {
        assert!(
            queue::raise_overdue(tx, at(15, 7, 30))?.is_empty(),
            "due, not yet late"
        );
        let before = queue::queue(tx, "lead-1", at(15, 7, 30))?;
        assert!(before.iter().all(|r| !r.overdue));
        let alerted = queue::raise_overdue(tx, at(15, 9, 0))?;
        assert_eq!(alerted, [(p_app.to_owned(), 2)]);
        assert!(
            queue::raise_overdue(tx, at(16, 9, 0))?.is_empty(),
            "one alert per round"
        );
        let after = queue::queue(tx, "lead-1", at(16, 9, 0))?;
        let late = after.iter().find(|r| r.round == 2).unwrap();
        assert!(late.overdue);
        assert_eq!(
            late.alert_raised_at.as_deref(),
            Some("2026-07-15T09:00:00+07:00")
        );
        let done = after.iter().find(|r| r.round == 1).unwrap();
        assert!(
            !done.overdue && done.alert_raised_at.is_none(),
            "a decided round is never late"
        );
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.round_alerts").await,
        1
    );

    // 9. Late is not the end: the reviewer can still decide, and the round stops being
    // overdue. Approval ends the application at approved.
    run(&pool, move |tx| {
        // A reviewer who joined the applicant's organizer after being assigned can neither
        // read a proof nor decide, until the membership ends.
        let proof = queue::queue(tx, "rev-2", at(16, 10, 0))?
            .iter()
            .find(|r| r.round == 2)
            .unwrap()
            .proofs[0]
            .id
            .clone();
        tx.execute(
            "INSERT INTO organizers.memberships (organizer_id, user_id, role)
             SELECT $1::text::uuid, id, 'staff' FROM identity.user_refs
             WHERE legacy_user_id = 'rev-2'",
            &[&p_org],
        )?;
        refused(queue::proof(tx, "rev-2", p_app, &proof, at(16, 10, 0)));
        refused(queue::decide(
            tx,
            &Audit::new("rev-2", at(16, 10, 0)),
            p_app,
            2,
            Outcome::Approved,
            "Proofs match the answers.",
        ));
        tx.execute(
            "UPDATE organizers.memberships SET revoked_at = now()
             WHERE organizer_id = $1::text::uuid
               AND user_id = (SELECT id FROM identity.user_refs WHERE legacy_user_id = 'rev-2')",
            &[&p_org],
        )?;
        let decided = queue::decide(
            tx,
            &Audit::new("rev-2", at(16, 10, 0)),
            p_app,
            2,
            Outcome::Approved,
            "Proofs match the answers.",
        )?;
        assert_eq!(decided.round.application_status, "approved");
        assert!(!decided.round.overdue);
        let form = application_form::read(tx, ALPHA, p_org, Some(p_app))?;
        assert_eq!(form.status, "approved");
        assert_eq!(form.rounds[1].outcome.as_deref(), Some("approved"));
        assert!(!form.editable);
        // An approved application accepts no further round.
        conflict(queue::decide(
            tx,
            &Audit::new("rev-2", at(16, 10, 5)),
            p_app,
            2,
            Outcome::Rejected,
            "Changed my mind",
        ));
        Ok(())
    })
    .await
    .unwrap();

    // 10. A revoked grant stops the next call.
    run(&pool, move |tx| {
        assert!(access::revoke_platform(
            tx,
            "rev-1",
            queue::REVIEW,
            "officer-1",
            "case-f0203"
        )?);
        refused(queue::queue(tx, "rev-1", at(16, 11, 0)));
        refused(queue::proof(
            tx,
            "rev-1",
            p_app,
            proof_ids[0],
            at(16, 11, 0),
        ));
        Ok(())
    })
    .await
    .unwrap();

    http(&pool, b_org, b_app).await;
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, header::HeaderMap, Vec<u8>) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let payload = match body {
        Some(body) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            serde_json::to_vec(&body).unwrap()
        }
        None => Vec::new(),
    };
    let response = app
        .clone()
        .oneshot(request.body(Body::from(payload)).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    (
        parts.status,
        parts.headers,
        to_bytes(body, usize::MAX).await.unwrap().to_vec(),
    )
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or(Value::Null)
}

/// The routes Console calls: bearer session for the Console app, grants checked by Core,
/// the proof as a private attachment, and one result mail per decided round.
async fn http(pool: &Pool, p_org: &'static str, p_app: &'static str) {
    let config = Config::from_env().expect("Core settings in the environment");
    let app = organizer::router(pool.clone(), &config);
    // A second application, submitted on a Friday evening so it is due on a Wednesday.
    let tokens = run(pool, move |tx| {
        complete(tx, BETA, p_org, p_app, at(17, 20, 0))?;
        grant(tx, "rev-1", queue::REVIEW);
        let session = |id: &str, app| sessions::create_session(tx, id, app, SystemTime::now());
        Ok([
            session("lead-1", SessionApp::Console)?,
            session("rev-1", SessionApp::Console)?,
            session("rev-2", SessionApp::Console)?,
            session("plain-1", SessionApp::Console)?,
            session("lead-1", SessionApp::Organizer)?,
            session(BETA, SessionApp::Console).unwrap_or_default(),
        ])
    })
    .await
    .unwrap();
    let [lead, reviewer, other, plain, wrong_app, buyer] = tokens.each_ref().map(String::as_str);
    let base = "/api/v1/organizer-verification";
    let round = format!("{base}/applications/{p_app}/rounds/1");

    // Signed out, a session for another app, a buyer and staff with no grant all fail closed.
    assert_eq!(
        send(&app, "GET", &format!("{base}/queue"), None, None)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    for token in [wrong_app, buyer, plain] {
        let status = send(&app, "GET", &format!("{base}/queue"), Some(token), None)
            .await
            .0;
        assert!(
            matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
            "{status}"
        );
    }

    let (status, headers, body) =
        send(&app, "GET", &format!("{base}/queue"), Some(lead), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let queued = json_of(&body);
    let mine = queued["rounds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["applicationId"] == p_app)
        .expect("the new application is queued");
    // Friday 20:00 WIB is outside service hours, and the queue says so.
    assert_eq!(mine["receivedInService"], false);
    assert_eq!(mine["reviewDueAt"], "2026-07-22T20:00:00+07:00");
    assert_eq!(queued["serviceHours"], "09:00-17:00 WIB");
    assert!(queued["serviceOpen"].is_boolean());

    let (status, _, body) = send(
        &app,
        "PUT",
        &format!("{round}/reviewer"),
        Some(lead),
        Some(json!({ "reviewer": "rev-1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert_eq!(json_of(&body)["state"], "in_review");
    assert_eq!(
        send(
            &app,
            "PUT",
            &format!("{round}/reviewer"),
            Some(reviewer),
            Some(json!({ "reviewer": "rev-1" }))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            &app,
            "PUT",
            &format!("{round}/reviewer"),
            Some(lead),
            Some(json!({ "reviewer": "rev-1", "extra": 1 }))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // The proof is a private attachment for the assigned reviewer only.
    let (_, _, body) = send(&app, "GET", &format!("{base}/queue"), Some(reviewer), None).await;
    let proof = json_of(&body)["rounds"][0]["proofs"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("{base}/applications/{p_app}/documents/{proof}");
    let (status, headers, bytes) = send(&app, "GET", &path, Some(reviewer), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bytes, PNG);
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::CONTENT_DISPOSITION], "attachment");
    assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    for token in [lead, other, plain] {
        assert_eq!(
            send(&app, "GET", &path, Some(token), None).await.0,
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        send(&app, "GET", &path, None, None).await.0,
        StatusCode::UNAUTHORIZED
    );

    // Decisions: bad outcome and missing reason are rejected, the unassigned reviewer is
    // refused, and the assigned one records the result and queues one mail.
    let decision = format!("{round}/decision");
    for body in [
        json!({ "outcome": "maybe", "reason": "x" }),
        json!({ "outcome": "rejected" }),
        json!({ "outcome": "rejected", "reason": " " }),
    ] {
        assert_eq!(
            send(&app, "POST", &decision, Some(reviewer), Some(body))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(
        send(
            &app,
            "POST",
            &decision,
            Some(other),
            Some(json!({ "outcome": "rejected", "reason": "No" }))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(count_mail(pool).await, 0);
    let verdict = json!({ "outcome": "rejected", "reason": "The identity proof is unreadable." });
    let (status, _, body) = send(
        &app,
        "POST",
        &decision,
        Some(reviewer),
        Some(verdict.clone()),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&body)
    );
    assert_eq!(json_of(&body)["applicationStatus"], "rejected");
    let (status, _, _) = send(&app, "POST", &decision, Some(reviewer), Some(verdict)).await;
    assert_eq!(status, StatusCode::OK, "a replay is not a second decision");
    assert_eq!(
        send(
            &app,
            "POST",
            &decision,
            Some(reviewer),
            Some(json!({ "outcome": "approved", "reason": "Second thoughts" }))
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        count_mail(pool).await,
        1,
        "one mail for the round, however often it is decided"
    );

    // The mail names no outcome and no reason, goes to the owner, and is sent like any
    // queued mail. Without a provider the Worker records that it stayed local.
    let (kind, account, link, locale, state, recipient): (
        String,
        String,
        String,
        String,
        String,
        Option<String>,
    ) = run(pool, move |tx| {
        let row = tx.query_one(
            "SELECT kind, account_id, link, locale, state, recipient
                 FROM notifications.deliveries WHERE kind = 'application-result'",
            &[],
        )?;
        Ok((
            row.try_get(0)?,
            row.try_get(1)?,
            row.try_get(2)?,
            row.try_get(3)?,
            row.try_get(4)?,
            row.try_get(5)?,
        ))
    })
    .await
    .unwrap();
    assert_eq!(
        (kind.as_str(), account.as_str(), state.as_str()),
        ("application-result", BETA, "queued")
    );
    assert_eq!(recipient.as_deref(), Some("beta@example.invalid"));
    assert_eq!(
        link,
        format!("{}/applications/{p_org}", config.sites.organizer.origin)
    );
    assert_eq!(locale, "id");
    assert!(!link.contains("reject") && !link.contains("unreadable"));
    assert!(
        notifications::send_next(pool, &Route::<HttpTransport>::Local)
            .await
            .unwrap()
    );
    let after: String = run(pool, move |tx| {
        Ok(tx
            .query_one(
                "SELECT state FROM notifications.deliveries WHERE kind = 'application-result'",
                &[],
            )?
            .try_get(0)?)
    })
    .await
    .unwrap();
    assert!(
        matches!(after.as_str(), "unconfigured" | "local_captured"),
        "the owner gate let the mail through: {after}"
    );
}

async fn count_mail(pool: &Pool) -> i64 {
    count(
        pool,
        "SELECT count(*) FROM notifications.deliveries WHERE kind = 'application-result'",
    )
    .await
}
