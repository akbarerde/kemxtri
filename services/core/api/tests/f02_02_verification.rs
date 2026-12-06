//! F02-02 acceptance on a disposable PostgreSQL 17 database with synthetic data.
//!
//! Needs `KEMXTRI_F02_02_DATABASE_URL`. The HTTP part also reads the Core settings
//! from the environment (`DATABASE_URL` for the same database, `DATA_DIR`, and
//! `ORGANIZER_DOCUMENT_MAX_BYTES=2097152`).
//!
//! Drives the application form through the repository the HTTP routes call: an
//! incomplete application stays a draft, a complete one records its arrival and
//! deadline, the summary hides tax and account numbers, and every tenant boundary
//! refuses with the same answer.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use kemxtri_api::{
    auth::{self, policy::SessionApp, store as sessions},
    config::Config,
    organizer::{self, review_due_ms},
    services,
};
use kemxtri_kernel::work_calendar::PilotWorkCalendar;
use kemxtri_organizer::application_form::{self, DocumentKind, Edit, Fields};
use kemxtri_organizer::onboarding::{Kind, start_draft};
use kemxtri_postgres::{
    Audit, ModuleMigrations, Pool, SYSTEM_MIGRATIONS, Tx, error::CommandError, migrate, run,
};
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
        Pool::connect(&std::env::var("KEMXTRI_F02_02_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap()
}

fn modules() -> Vec<ModuleMigrations> {
    let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
    modules.extend(services::migrations());
    modules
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

fn organization() -> Fields {
    Fields {
        company_phone: "+62 21 5550100".into(),
        nib: "0000000000001".into(),
        responsible_name: "Fixture Representative".into(),
        ..personal()
    }
}

fn edit(expected: i64, fields: &Fields, consent: bool) -> Edit<'_> {
    Edit {
        expected,
        fields,
        access_granted: consent,
        profile_version: Some(7),
    }
}

fn friday_evening_ms() -> i64 {
    let at = Date::from_calendar_date(2026, Month::July, 3)
        .unwrap()
        .with_hms(20, 0, 0)
        .unwrap()
        .assume_offset(UtcOffset::from_hms(7, 0, 0).unwrap());
    at.unix_timestamp() * 1000
}

fn submit(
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

#[tokio::test]
#[ignore = "requires an empty disposable PostgreSQL 17 database"]
async fn the_form_keeps_drafts_private_and_records_complete_rounds() {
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

    let (p_org, p_app, o_org, o_app, b_org, b_app) = run(&pool, move |tx| {
        let personal = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-p", Kind::Personal)?;
        let company = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-o", Kind::Organization)?;
        let beta = start_draft(tx, &Audit::new(BETA, 0), "beta-o", Kind::Organization)?;
        Ok((
            personal.organizer_id,
            personal.application_id,
            company.organizer_id,
            company.application_id,
            beta.organizer_id,
            beta.application_id,
        ))
    })
    .await
    .unwrap();
    let [p_org, p_app, o_org, o_app, b_org, b_app] =
        [p_org, p_app, o_org, o_app, b_org, b_app].map(keep);

    // 1. A new draft is empty and editable. The owner's Hub contact is offered once.
    run(&pool, move |tx| {
        let form = application_form::read(tx, ALPHA, p_org, Some(p_app))?;
        assert_eq!((form.version, form.editable), (0, true));
        assert_eq!((form.kind, form.status.as_str()), ("personal", "draft"));
        assert_eq!(form.fields, Fields::default());
        assert!(form.documents.is_empty() && form.submission.is_none());
        let contact = form.contact.expect("prefill from the owner's own profile");
        assert_eq!(
            (
                contact.address.as_str(),
                contact.phone.as_str(),
                contact.profile_version
            ),
            ("Fixture Address A", "SYNTH-PHONE-A", 7)
        );
        // The Organization draft of the same account reads the same profile, and an
        // account with no profile has nothing to offer.
        assert!(
            application_form::read(tx, ALPHA, o_org, None)?
                .contact
                .is_some()
        );
        let beta = application_form::read(tx, BETA, b_org, Some(b_app))?;
        assert_eq!(
            beta.contact.map(|c| c.address),
            Some("Fixture Address B".into())
        );
        Ok(())
    })
    .await
    .unwrap();

    // 2. An incomplete application saves as a draft and cannot be submitted.
    run(&pool, move |tx| {
        let audit = Audit::new(ALPHA, 0);
        let partial = Fields {
            name: "Fixture Person".into(),
            address: "Jalan Fixture 1".into(),
            ..Fields::default()
        };
        let saved = application_form::save(tx, &audit, p_org, p_app, edit(0, &partial, false))?;
        assert_eq!((saved.version, saved.status.as_str()), (1, "draft"));
        assert_eq!(saved.fields, partial);
        assert!(!saved.access_granted);
        assert!(saved.contact.is_none(), "saved answers replace the prefill");
        // A second tab that still holds version 0, or a stale 5, loses.
        conflict(application_form::save(
            tx,
            &audit,
            p_org,
            p_app,
            edit(0, &partial, false),
        ));
        conflict(application_form::save(
            tx,
            &audit,
            p_org,
            p_app,
            edit(5, &partial, false),
        ));
        // Values that cannot be right are refused even in a draft.
        for (field, bad) in [
            (
                "email",
                Fields {
                    email: "no-at-sign".into(),
                    ..personal()
                },
            ),
            (
                "postalCode",
                Fields {
                    postal_code: "12".into(),
                    ..personal()
                },
            ),
            (
                "taxId",
                Fields {
                    tax_id: "NPWP".into(),
                    ..personal()
                },
            ),
            (
                "companyPhone",
                Fields {
                    company_phone: "0211234".into(),
                    ..personal()
                },
            ),
            (
                "name",
                Fields {
                    name: "x".repeat(81),
                    ..personal()
                },
            ),
        ] {
            invalid(
                application_form::save(tx, &audit, p_org, p_app, edit(1, &bad, false)),
                field,
            );
        }
        // Submitting says what is still missing and changes nothing.
        match submit(tx, ALPHA, p_org, p_app, friday_evening_ms()) {
            Err(CommandError::Validation { text, .. }) => {
                assert_eq!(text.key, "error.organizer.incomplete");
                let value = format!("{:?}", text.params);
                for needed in [
                    "email",
                    "taxId",
                    "accountNumber",
                    "accessGranted",
                    "identity",
                    "bank",
                    "tax",
                ] {
                    assert!(value.contains(needed), "{needed} in {value}");
                }
                assert!(!value.contains("companyPhone") && !value.contains("nib"));
            }
            other => panic!("{other:?}"),
        }
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.application_rounds").await,
        0
    );
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.applications WHERE status <> 'draft'"
        )
        .await,
        0
    );

    // 3. Proofs: only the kinds of the type, a replacement drops an unsubmitted copy, and
    //    download answers only for the owning application.
    run(&pool, move |tx| {
        refused(upload(tx, BETA, p_org, p_app, DocumentKind::Identity));
        refused(upload(tx, ALPHA, p_org, b_app, DocumentKind::Identity));
        invalid(upload(tx, ALPHA, p_org, p_app, DocumentKind::Nib), "kind");
        let first = upload(tx, ALPHA, p_org, p_app, DocumentKind::Identity)?;
        let second = upload(tx, ALPHA, p_org, p_app, DocumentKind::Identity)?;
        assert_ne!(first.id, second.id);
        upload(tx, ALPHA, p_org, p_app, DocumentKind::Bank)?;
        upload(tx, ALPHA, p_org, p_app, DocumentKind::Tax)?;
        let form = application_form::read(tx, ALPHA, p_org, Some(p_app))?;
        let kinds: Vec<_> = form.documents.iter().map(|d| d.kind).collect();
        assert_eq!(kinds, ["identity", "bank", "tax"]);
        assert!(form.documents.iter().all(|d| d.id != first.id));
        let (media, bytes) = application_form::document(tx, ALPHA, p_org, p_app, &second.id)?;
        assert_eq!((media.as_str(), bytes.as_slice()), ("image/png", PNG));
        // A replaced copy that no submitted round used is not kept.
        refused(application_form::document(
            tx, ALPHA, p_org, p_app, &first.id,
        ));
        for (account, organizer, application, id) in [
            (BETA, p_org, p_app, second.id.as_str()),
            (ALPHA, o_org, o_app, second.id.as_str()),
            (ALPHA, p_org, b_app, second.id.as_str()),
            (ALPHA, p_org, p_app, "not-a-uuid"),
            (ALPHA, p_org, p_app, "00000000-0000-4000-8000-000000000000"),
        ] {
            refused(application_form::document(
                tx,
                account,
                organizer,
                application,
                id,
            ));
        }
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.application_documents WHERE superseded_at IS NULL"
        )
        .await,
        3
    );

    // 4. A complete Personal application records the arrival and the deadline.
    //    Friday 20:00 WIB is due Wednesday 20:00 WIB: Monday, Tuesday, Wednesday.
    run(&pool, move |tx| {
        let audit = Audit::new(ALPHA, 0);
        let full = personal();
        application_form::save(tx, &audit, p_org, p_app, edit(1, &full, true))?;
        let sent = submit(tx, ALPHA, p_org, p_app, friday_evening_ms())?;
        assert_eq!((sent.status.as_str(), sent.editable), ("submitted", false));
        let round = sent.submission.clone().expect("round recorded");
        assert_eq!(round.round, 1);
        assert_eq!(round.submitted_at, "2026-07-03T20:00:00+07:00");
        assert_eq!(round.review_due_at, "2026-07-08T20:00:00+07:00");
        assert_eq!(round.masked_tax_id, "****0123");
        assert_eq!(round.masked_account_number, "****4567");
        // A retry after a lost answer returns the same round and writes nothing.
        let again = submit(tx, ALPHA, p_org, p_app, friday_evening_ms() + 60_000)?;
        assert_eq!(again.submission, Some(round));
        // While it waits for review, nothing about it changes.
        conflict(application_form::save(
            tx,
            &audit,
            p_org,
            p_app,
            edit(2, &full, true),
        ));
        conflict(upload(tx, ALPHA, p_org, p_app, DocumentKind::Bank));
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.application_rounds").await,
        1
    );

    // 5. A correction after a revision request starts round two and keeps round one.
    run(&pool, move |tx| {
        tx.execute(
            "INSERT INTO organizers.application_decisions
                 (organizer_id, application_id, round, outcome, decided_by, decided_at, reason, source_ref)
             VALUES ($1::text::uuid, $2::text::uuid, 1, 'revision_required', 'legacy-reviewer',
                     now(), 'Fixture reason', 'f02-02-fixture')",
            &[&p_org, &p_app],
        )?;
        tx.execute(
            "UPDATE organizers.applications SET status = 'revision_required' WHERE id::text = $1",
            &[&p_app],
        )?;
        let audit = Audit::new(ALPHA, 0);
        let reopened = application_form::read(tx, ALPHA, p_org, Some(p_app))?;
        assert!(reopened.editable && reopened.access_granted);
        let fixed = Fields { account_number: "0000-0000-9999".into(), ..personal() };
        application_form::save(tx, &audit, p_org, p_app, edit(reopened.version, &fixed, true))?;
        upload(tx, ALPHA, p_org, p_app, DocumentKind::Bank)?;
        // Upload again before the next round: the first correction was never
        // submitted and goes, while round one's copy stays for comparison.
        upload(tx, ALPHA, p_org, p_app, DocumentKind::Bank)?;
        let kept: i64 = tx
            .query_one(
                "SELECT count(*) FROM organizers.application_documents
                 WHERE application_id = $1::text::uuid AND kind = 'bank'",
                &[&p_app],
            )?
            .try_get(0)?;
        assert_eq!(kept, 2, "round one's proof and the current one");
        let later = friday_evening_ms() + 24 * 3_600_000;
        let second = submit(tx, ALPHA, p_org, p_app, later)?;
        let round = second.submission.unwrap();
        assert_eq!((round.round, round.masked_account_number.as_str()), (2, "****9999"));
        // Saturday 20:00 counts from the real event: Mon, Tue, Wed after it.
        assert_eq!(round.submitted_at, "2026-07-04T20:00:00+07:00");
        assert_eq!(round.review_due_at, "2026-07-08T20:00:00+07:00");
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        count(&pool, "SELECT count(*) FROM organizers.application_rounds").await,
        2
    );
    // The refusal is caught in SQL, so the test connection stays healthy.
    run(&pool, move |tx| {
        tx.batch(
            "DO $$ BEGIN
                 UPDATE organizers.application_rounds SET round = round;
                 RAISE EXCEPTION 'a submitted round changed';
             EXCEPTION WHEN check_violation THEN NULL;
             END $$",
        )?;
        Ok(())
    })
    .await
    .unwrap();

    // 6. Organization needs its own company phone, NIB and four proofs.
    run(&pool, move |tx| {
        let audit = Audit::new(ALPHA, 0);
        let full = organization();
        application_form::save(tx, &audit, o_org, o_app, edit(0, &full, true))?;
        invalid(
            application_form::save(
                tx,
                &audit,
                o_org,
                o_app,
                edit(
                    1,
                    &Fields {
                        company_phone: "abc".into(),
                        ..full.clone()
                    },
                    true,
                ),
            ),
            "companyPhone",
        );
        for kind in [
            DocumentKind::Nib,
            DocumentKind::Identity,
            DocumentKind::Bank,
        ] {
            upload(tx, ALPHA, o_org, o_app, kind)?;
        }
        match submit(tx, ALPHA, o_org, o_app, friday_evening_ms()) {
            Err(CommandError::Validation { text, .. }) => {
                assert!(format!("{:?}", text.params).contains("tax"));
            }
            other => panic!("{other:?}"),
        }
        let without_phone = Fields {
            company_phone: String::new(),
            ..full.clone()
        };
        application_form::save(tx, &audit, o_org, o_app, edit(1, &without_phone, true))?;
        upload(tx, ALPHA, o_org, o_app, DocumentKind::Tax)?;
        match submit(tx, ALPHA, o_org, o_app, friday_evening_ms()) {
            Err(CommandError::Validation { text, .. }) => {
                let value = format!("{:?}", text.params);
                assert!(value.contains("companyPhone") && !value.contains("tax,"));
            }
            other => panic!("{other:?}"),
        }
        application_form::save(tx, &audit, o_org, o_app, edit(2, &full, true))?;
        let sent = submit(tx, ALPHA, o_org, o_app, friday_evening_ms())?;
        assert_eq!(sent.submission.unwrap().masked_tax_id, "****0123");
        Ok(())
    })
    .await
    .unwrap();

    // 7. Tenant boundaries: the same refusal for another account, another organizer,
    //    another application, a revoked membership and a missing grant.
    run(&pool, move |tx| {
        for (account, organizer, named) in [
            (BETA, p_org, Some(p_app)),
            (BETA, p_org, None),
            (ALPHA, b_org, Some(b_app)),
            (ALPHA, p_org, Some(o_app)),
            (ALPHA, o_org, Some(p_app)),
            (ALPHA, "not-a-uuid", None),
            ("legacy-staff", p_org, None),
            ("unknown-account", p_org, None),
        ] {
            refused(application_form::read(tx, account, organizer, named));
        }
        // No write without the write grant, no prefill without the profile grant.
        tx.execute(
            "DELETE FROM organizers.membership_permissions
             WHERE permission = 'organizers.applications.write'
               AND membership_id IN (SELECT id FROM organizers.memberships WHERE organizer_id::text = $1)",
            &[&b_org],
        )?;
        application_form::read(tx, BETA, b_org, Some(b_app))?;
        refused(application_form::save(tx, &Audit::new(BETA, 0), b_org, b_app, edit(0, &organization(), true)));
        refused(upload(tx, BETA, b_org, b_app, DocumentKind::Nib));
        tx.execute(
            "DELETE FROM organizers.membership_permissions
             WHERE permission = 'organizers.profiles.read'
               AND membership_id IN (SELECT id FROM organizers.memberships WHERE organizer_id::text = $1)",
            &[&b_org],
        )?;
        assert!(application_form::read(tx, BETA, b_org, Some(b_app))?.contact.is_none());
        tx.execute(
            "UPDATE organizers.memberships SET revoked_at = now() WHERE organizer_id::text = $1",
            &[&p_org],
        )?;
        refused(application_form::read(tx, ALPHA, p_org, Some(p_app)));
        refused(application_form::document(tx, ALPHA, p_org, p_app, "00000000-0000-4000-8000-000000000000"));
        // The other organizer of the same account is unaffected.
        application_form::read(tx, ALPHA, o_org, Some(o_app))?;
        Ok(())
    })
    .await
    .unwrap();

    // 8. Neither the audit trail nor the summary holds a full number.
    for secret in [
        "00.000.000.0-000.123",
        "0000-0000-4567",
        "0000-0000-9999",
        "0000000000000001",
    ] {
        let leaked = run(&pool, move |tx| {
            Ok(tx
                .query_one(
                    "SELECT count(*) FROM audit.audit_logs WHERE target_ref::text LIKE '%' || $1 || '%'",
                    &[&secret],
                )?
                .get::<_, i64>(0))
        })
        .await
        .unwrap();
        assert_eq!(leaked, 0, "{secret} in the audit trail");
    }
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM organizers.application_rounds
             WHERE masked_tax_id !~ '^[*]{4}[0-9]{0,4}$' OR masked_account_number ~ '[0-9]{5}'"
        )
        .await,
        0
    );
    http(&pool).await;
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}

const ORIGIN: &str = "http://localhost:3002";

async fn send(
    app: &Router,
    method: &str,
    path: &str,
    token: Option<&str>,
    origin: bool,
    content_type: Option<&str>,
    body: Vec<u8>,
) -> (StatusCode, header::HeaderMap, Vec<u8>) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::COOKIE, format!("kemxtri-organizer={token}"));
    }
    if origin {
        request = request.header(header::ORIGIN, ORIGIN);
    }
    if let Some(content_type) = content_type {
        request = request.header(header::CONTENT_TYPE, content_type);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body)).unwrap())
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

/// The HTTP surface of the same repository: session, origin, body limits, the status
/// codes and headers a browser sees.
async fn http(pool: &Pool) {
    let config = Config::from_env().expect("Core settings in the environment");
    assert_eq!(config.organizer_document_max_bytes, 2 * 1024 * 1024);
    let app = organizer::router(pool.clone(), &config);
    let (alpha, beta, fresh_org, fresh_app) = run(pool, move |tx| {
        let draft = start_draft(tx, &Audit::new(ALPHA, 0), "alpha-http", Kind::Personal)?;
        Ok((
            sessions::create_session(tx, ALPHA, SessionApp::Organizer, SystemTime::now())?,
            sessions::create_session(tx, BETA, SessionApp::Organizer, SystemTime::now())?,
            draft.organizer_id,
            draft.application_id,
        ))
    })
    .await
    .unwrap();
    let base = format!("/api/v1/organizers/{fresh_org}");
    let named = format!("applicationId={fresh_app}");
    let form = format!("{base}/verification");
    let (alpha, beta) = (alpha.as_str(), beta.as_str());

    // Signed out, another account and a malformed organizer all fail closed.
    assert_eq!(
        send(&app, "GET", &form, None, false, None, vec![]).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(&app, "GET", &form, Some(beta), false, None, vec![])
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let bad = "/api/v1/organizers/not-a-uuid/verification";
    assert_eq!(
        send(&app, "GET", bad, Some(alpha), false, None, vec![])
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let wrong = format!("{form}?applicationId=00000000-0000-4000-8000-000000000000");
    assert_eq!(
        send(&app, "GET", &wrong, Some(alpha), false, None, vec![])
            .await
            .0,
        StatusCode::FORBIDDEN
    );

    let (status, headers, body) = send(&app, "GET", &form, Some(alpha), false, None, vec![]).await;
    let loaded = json_of(&body);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(loaded["applicationId"], fresh_app);
    assert_eq!(
        (loaded["kind"].as_str(), loaded["version"].as_i64()),
        (Some("personal"), Some(0))
    );
    assert_eq!(loaded["maxAttachmentBytes"], 2 * 1024 * 1024);
    assert_eq!(loaded["contact"]["address"], "Fixture Address A");

    // A save needs the site's origin, the stored application and the loaded version.
    let save = |version: i64, fields: Value, consent: bool| {
        serde_json::to_vec(&json!({
            "applicationId": fresh_app, "version": version, "fields": fields,
            "accessGranted": consent, "profileVersion": 7
        }))
        .unwrap()
    };
    let draft = serde_json::to_value(personal()).unwrap();
    let json_type = Some("application/json");
    let (status, ..) = send(
        &app,
        "PATCH",
        &form,
        Some(alpha),
        false,
        json_type,
        save(0, draft.clone(), true),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "no origin");
    let (status, _, body) = send(
        &app,
        "PATCH",
        &form,
        Some(alpha),
        true,
        json_type,
        save(0, json!({"email": "no"}), true),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        json_of(&body)
    );
    let (status, _, body) = send(
        &app,
        "PATCH",
        &form,
        Some(alpha),
        true,
        json_type,
        save(0, json!({"surprise": "x"}), true),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        json_of(&body)
    );
    let (status, _, body) = send(
        &app,
        "PATCH",
        &form,
        Some(alpha),
        true,
        json_type,
        save(0, draft.clone(), true),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", json_of(&body));
    assert_eq!(json_of(&body)["version"], 1);
    let (status, ..) = send(
        &app,
        "PATCH",
        &form,
        Some(alpha),
        true,
        json_type,
        save(0, draft.clone(), true),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "stale version");

    // Submitting before the proofs exist names what is missing.
    let submit = format!("{base}/submit-verification");
    let submit_body = serde_json::to_vec(&json!({"applicationId": fresh_app})).unwrap();
    let (status, _, body) = send(
        &app,
        "POST",
        &submit,
        Some(alpha),
        true,
        json_type,
        submit_body.clone(),
    )
    .await;
    let missing = json_of(&body);
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(missing["key"], "error.organizer.incomplete");
    assert!(missing.to_string().contains("identity"));

    // Proofs: the file rules answer with a reason, a large valid-looking file passes
    // the body limit, and a file over the configured limit is refused by size.
    let put = |kind: &str| format!("{base}/verification/documents/{kind}?{named}");
    let png = Some("image/png");
    let (status, _, body) = send(
        &app,
        "PUT",
        &put("identity"),
        Some(beta),
        true,
        png,
        PNG.to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", json_of(&body));
    let (status, ..) = send(
        &app,
        "PUT",
        &put("identity"),
        Some(alpha),
        false,
        png,
        PNG.to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "no origin");
    let (status, _, body) = send(
        &app,
        "PUT",
        &put("nib"),
        Some(alpha),
        true,
        png,
        PNG.to_vec(),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        json_of(&body)
    );
    let (status, _, body) = send(
        &app,
        "PUT",
        &put("identity"),
        Some(alpha),
        true,
        Some("application/pdf"),
        PNG.to_vec(),
    )
    .await;
    assert_eq!(
        json_of(&body)["key"],
        "error.organizer.document.unsupported"
    );
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _, body) = send(
        &app,
        "PUT",
        &put("identity"),
        Some(alpha),
        true,
        png,
        vec![],
    )
    .await;
    assert_eq!(json_of(&body)["key"], "error.organizer.document.empty");
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut truncated = PNG.to_vec();
    truncated.truncate(truncated.len() - 12);
    let (status, _, body) = send(
        &app,
        "PUT",
        &put("identity"),
        Some(alpha),
        true,
        png,
        truncated,
    )
    .await;
    assert_eq!(json_of(&body)["key"], "error.organizer.document.invalid");
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut big = PNG.to_vec();
    big.resize(1536 * 1024, 0);
    let (status, _, body) = send(&app, "PUT", &put("identity"), Some(alpha), true, png, big).await;
    assert_ne!(status, StatusCode::PAYLOAD_TOO_LARGE, "{}", json_of(&body));
    let mut over = PNG.to_vec();
    over.resize(2 * 1024 * 1024 + 1, 0);
    let (status, ..) = send(&app, "PUT", &put("identity"), Some(alpha), true, png, over).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    let mut receipts = Vec::new();
    for kind in ["identity", "bank", "tax"] {
        let (status, _, body) = send(
            &app,
            "PUT",
            &put(kind),
            Some(alpha),
            true,
            png,
            PNG.to_vec(),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{}", json_of(&body));
        let receipt = json_of(&body);
        assert_eq!(receipt["kind"], kind);
        assert_eq!(
            receipt.as_object().map(|o| o.len()),
            Some(2),
            "receipt is id and kind only"
        );
        receipts.push(receipt["id"].as_str().unwrap().to_owned());
    }

    // Download: private attachment for the owner, the same refusal for everyone else.
    let get = |id: &str| format!("{base}/verification/documents/{id}?{named}");
    let (status, headers, body) = send(
        &app,
        "GET",
        &get(&receipts[0]),
        Some(alpha),
        false,
        None,
        vec![],
    )
    .await;
    assert_eq!((status, body.as_slice()), (StatusCode::OK, PNG));
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::CONTENT_DISPOSITION], "attachment");
    assert_eq!(headers[header::CACHE_CONTROL], "private, no-store");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    for (token, id) in [
        (Some(beta), receipts[0].as_str()),
        (None, receipts[0].as_str()),
        (Some(alpha), "nope"),
    ] {
        let (status, ..) = send(&app, "GET", &get(id), token, false, None, vec![]).await;
        assert!(
            matches!(status, StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED),
            "{status}"
        );
    }

    // Consent comes with the save, the deadline with the submit.
    let (status, _, body) = send(
        &app,
        "POST",
        &submit,
        Some(beta),
        true,
        json_type,
        submit_body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", json_of(&body));
    let (status, _, body) = send(
        &app,
        "POST",
        &submit,
        Some(alpha),
        false,
        json_type,
        submit_body.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{}", json_of(&body));
    let (status, _, body) = send(
        &app,
        "POST",
        &submit,
        Some(alpha),
        true,
        json_type,
        submit_body.clone(),
    )
    .await;
    let sent = json_of(&body);
    assert_eq!(status, StatusCode::OK, "{sent}");
    assert_eq!(sent["status"], "submitted");
    let round = &sent["submission"];
    assert_eq!(round["round"], 1);
    assert_eq!(round["maskedTaxId"], "****0123");
    assert_eq!(round["maskedAccountNumber"], "****4567");
    assert!(round["submittedAt"].as_str().unwrap().ends_with("+07:00"));
    assert!(round["reviewDueAt"].as_str().unwrap() > round["submittedAt"].as_str().unwrap());
    for secret in ["00.000.000.0-000.123", "0000-0000-4567", "0000000000000001"] {
        assert!(
            !sent.to_string().contains(secret),
            "{secret} in the submitted view"
        );
    }
    let (status, _, again) = send(
        &app,
        "POST",
        &submit,
        Some(alpha),
        true,
        json_type,
        submit_body,
    )
    .await;
    assert_eq!(
        (status, json_of(&again)["submission"].clone()),
        (StatusCode::OK, round.clone())
    );
}
