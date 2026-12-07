//! F02-05 acceptance on a disposable PostgreSQL 17 database with synthetic data.
//!
//! Needs `KEMXTRI_F02_05_DATABASE_URL`. The HTTP part also reads the Core settings from
//! the environment (`DATABASE_URL` for the same database, `DATA_DIR`).
//!
//! UAT-001: one account owns a Personal organizer that is approved and an Organization
//! that is still under review. Private drafts stay private, publication, the public URL
//! and wristband payment follow the selected organizer's approval, and no permission
//! moves between organizers or accounts.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use kemxtri_activities::{Timestamp, store};
use kemxtri_api::{
    activities,
    auth::{policy::SessionApp, store as sessions},
    config::Config,
    maintenance,
};
use kemxtri_organizer::onboarding::{Kind, OWNER_PERMISSIONS, start_draft};
use kemxtri_postgres::{Audit, Pool, error::CommandError, migrate, run};
use serde_json::{Value, json};
use std::time::SystemTime;
use tower::ServiceExt;

const OWNER: &str = "f0205-owner";
const OTHER: &str = "f0205-other";
const BUYER: &str = "f0205-buyer";
const STAFF: &str = "f0205-staff";
// Synthetic one-pixel image headers, enough for the byte check.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\x06\0\0\0";
const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0, 0x10, b'J', b'F', b'I', b'F'];

async fn pool() -> Pool {
    tokio::task::spawn_blocking(|| {
        Pool::connect(&std::env::var("KEMXTRI_F02_05_DATABASE_URL").unwrap()).unwrap()
    })
    .await
    .unwrap()
}

fn keep(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

async fn count(pool: &Pool, sql: &'static str) -> i64 {
    run(pool, move |tx| Ok(tx.query_one(sql, &[])?.get::<_, i64>(0)))
        .await
        .unwrap()
}

/// Records a reviewer's decision and moves the application, as the verification queue does.
fn decide(
    tx: &kemxtri_postgres::Tx<'_>,
    organizer: &str,
    application: &str,
    round: i32,
    outcome: &str,
) {
    tx.execute(
        "INSERT INTO organizers.application_decisions
             (organizer_id, application_id, round, outcome, decided_by, decided_at, reason, source_ref)
         VALUES ($1::text::uuid, $2::text::uuid, $3, $4, 'f0205-reviewer', clock_timestamp(),
                 'fixture decision', $5)",
        &[&organizer, &application, &round, &outcome, &format!("f0205-fixture-{round}")],
    )
    .unwrap();
    tx.execute(
        "UPDATE organizers.applications SET status = $2 WHERE id = $1::text::uuid",
        &[&application, &outcome],
    )
    .unwrap();
}

fn permissions(tx: &kemxtri_postgres::Tx<'_>, organizer: &str, account: &str) -> Vec<String> {
    tx.query(
        "SELECT p.permission FROM organizers.membership_permissions p
         JOIN organizers.memberships m ON m.id = p.membership_id
         JOIN identity.user_refs u ON u.id = m.user_id
         WHERE m.organizer_id = $1::text::uuid AND u.legacy_user_id = $2
         ORDER BY p.permission",
        &[&organizer, &account],
    )
    .unwrap()
    .iter()
    .map(|row| row.get(0))
    .collect()
}

struct Reply {
    status: StatusCode,
    headers: header::HeaderMap,
    bytes: Vec<u8>,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes).unwrap_or(Value::Null)
    }

    fn key(&self) -> String {
        self.json()["key"].as_str().unwrap_or_default().to_owned()
    }
}

struct Client {
    app: Router,
    origin: String,
    cookie: String,
}

impl Client {
    async fn send(
        &self,
        method: &str,
        path: &str,
        session: Option<&str>,
        content_type: &str,
        body: Vec<u8>,
        origin: bool,
    ) -> Reply {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(token) = session {
            request = request.header(header::COOKIE, format!("{}={token}", self.cookie));
        }
        if origin {
            request = request.header(header::ORIGIN, &self.origin);
        }
        if !body.is_empty() {
            request = request.header(header::CONTENT_TYPE, content_type);
        }
        let response = self
            .app
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            bytes: to_bytes(body, usize::MAX).await.unwrap().to_vec(),
        }
    }

    async fn get(&self, path: &str, session: Option<&str>) -> Reply {
        self.send("GET", path, session, "", Vec::new(), false).await
    }

    async fn write(&self, method: &str, path: &str, session: &str, body: Value) -> Reply {
        self.send(
            method,
            path,
            Some(session),
            "application/json",
            serde_json::to_vec(&body).unwrap(),
            true,
        )
        .await
    }

    async fn create(&self, organizer: &str, session: &str, key: &str, name: &str) -> Reply {
        let mut request = Request::builder()
            .method("POST")
            .uri(format!("/api/v1/organizers/{organizer}/activities"))
            .header(header::COOKIE, format!("{}={session}", self.cookie))
            .header(header::ORIGIN, &self.origin)
            .header(header::CONTENT_TYPE, "application/json")
            .header("idempotency-key", key);
        request = request.header(header::ACCEPT, "application/json");
        let response = self
            .app
            .clone()
            .oneshot(
                request
                    .body(Body::from(json!({ "name": name }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let (parts, body) = response.into_parts();
        Reply {
            status: parts.status,
            headers: parts.headers,
            bytes: to_bytes(body, usize::MAX).await.unwrap().to_vec(),
        }
    }
}

fn at(offset_seconds: i64) -> String {
    Timestamp::from_second(Timestamp::now().as_second() + offset_seconds)
        .unwrap()
        .to_string()
}

fn activity_path(organizer: &str, activity: &str) -> String {
    format!("/api/v1/organizers/{organizer}/activities/{activity}")
}

/// A full draft body. The ticket sale is open now unless the caller changes it.
fn body(revision: i64, name: &str, tickets: Value) -> Value {
    json!({
        "revision": revision,
        "name": name,
        "description": "Synthetic fixture event.\nSecond line.",
        "location": "Fixture City",
        "venue": "Fixture Hall",
        "schedule": { "start": "2030-01-02T00:30", "end": "2030-01-02T03:00", "timeZone": "Asia/Jakarta" },
        "tickets": tickets,
    })
}

fn open_ticket() -> Value {
    json!([{
        "name": "Regular", "priceIdr": 150000, "quantity": 100,
        "saleStart": at(-86_400), "saleEnd": at(30 * 86_400),
    }])
}

#[tokio::test]
#[ignore = "requires an empty disposable PostgreSQL 17 database"]
async fn private_drafts_publication_and_the_public_url_follow_the_selected_organizer() {
    let pool = pool().await;
    {
        let pool = pool.clone();
        tokio::task::spawn_blocking(move || migrate(&pool, &maintenance::migrations()))
            .await
            .unwrap()
            .unwrap();
    }
    let config = Config::from_env().expect("Core settings in the environment");
    let client = Client {
        app: activities::router(pool.clone(), &config),
        origin: config.sites.organizer.origin.clone(),
        cookie: config.sites.organizer.cookie_name("kemxtri"),
    };

    // Accounts: one owner of two organizers, another organizer's owner, a buyer with no
    // membership and platform staff.
    let (alpha, alpha_app, beta, beta_app, gamma, gamma_app, tokens) = run(&pool, move |tx| {
        for (id, kind) in [
            (OWNER, "organizer"),
            (OTHER, "organizer"),
            (BUYER, "attendee"),
            (STAFF, "internal"),
        ] {
            tx.execute(
                "INSERT INTO accounts.users (id, email, name, verified, kind) VALUES ($1, $2, $3, true, $4)",
                &[&id, &format!("{id}@example.invalid"), &format!("Fixture {id}"), &kind],
            )?;
        }
        let alpha = start_draft(tx, &Audit::new(OWNER, 0), "alpha", Kind::Personal)?;
        let beta = start_draft(tx, &Audit::new(OWNER, 0), "beta", Kind::Organization)?;
        let gamma = start_draft(tx, &Audit::new(OTHER, 0), "gamma", Kind::Personal)?;
        let session = |id: &str| sessions::create_session(tx, id, SessionApp::Organizer, SystemTime::now());
        let tokens = [session(OWNER)?, session(OTHER)?, session(BUYER)?, session(STAFF)?];
        Ok((
            alpha.organizer_id,
            alpha.application_id,
            beta.organizer_id,
            beta.application_id,
            gamma.organizer_id,
            gamma.application_id,
            tokens,
        ))
    })
    .await
    .unwrap();
    let [alpha, alpha_app, beta, beta_app, gamma, gamma_app] =
        [alpha, alpha_app, beta, beta_app, gamma, gamma_app].map(keep);
    let [owner, other, buyer, staff] = tokens.each_ref().map(String::as_str);
    let activities_of = |organizer: &str| format!("/api/v1/organizers/{organizer}/activities");

    // 1. The owner grants: drafts from the start, publication only with approval.
    let (owner_alpha, owner_beta) = run(&pool, move |tx| {
        Ok((permissions(tx, alpha, OWNER), permissions(tx, beta, OWNER)))
    })
    .await
    .unwrap();
    for held in [&owner_alpha, &owner_beta] {
        for grant in OWNER_PERMISSIONS {
            assert!(held.iter().any(|p| p == grant), "{grant}");
        }
        assert!(!held.iter().any(|p| p == "activities.publish"));
    }

    // 2. Alpha is approved by a reviewer's decision, Beta stays under review. The publish
    // grant appears for Alpha's owner only.
    run(&pool, move |tx| {
        decide(tx, alpha, alpha_app, 1, "approved");
        decide(tx, gamma, gamma_app, 1, "approved");
        assert!(
            permissions(tx, alpha, OWNER)
                .iter()
                .any(|p| p == "activities.publish")
        );
        assert!(
            permissions(tx, gamma, OTHER)
                .iter()
                .any(|p| p == "activities.publish")
        );
        assert!(
            !permissions(tx, beta, OWNER)
                .iter()
                .any(|p| p == "activities.publish")
        );
        let _ = beta_app;
        Ok(())
    })
    .await
    .unwrap();

    // 3. Signed out, a buyer without a membership and platform staff are refused.
    let list_alpha = activities_of(alpha);
    assert_eq!(
        client.get(&list_alpha, None).await.status,
        StatusCode::UNAUTHORIZED
    );
    for who in [buyer, staff, other] {
        assert_eq!(
            client.get(&list_alpha, Some(who)).await.status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client.create(alpha, who, "k-refused", "No").await.status,
            StatusCode::FORBIDDEN
        );
    }
    // Writes need the site's own origin.
    let no_origin = client
        .send(
            "POST",
            &list_alpha,
            Some(owner),
            "application/json",
            b"{}".to_vec(),
            false,
        )
        .await;
    assert_eq!(no_origin.status, StatusCode::FORBIDDEN);

    // 4. UAT-001, Beta (under review): the owner prepares a private draft with a
    // schedule across midnight, tickets and a photo.
    let created = client
        .create(beta, owner, "beta-draft-1", "Fixture Festival")
        .await;
    assert_eq!(
        created.status,
        StatusCode::CREATED,
        "{}",
        String::from_utf8_lossy(&created.bytes)
    );
    let beta_activity = created.json()["id"].as_str().unwrap().to_owned();
    let replay = client
        .create(beta, owner, "beta-draft-1", "Fixture Festival")
        .await;
    assert_eq!(replay.status, StatusCode::OK);
    assert_eq!(replay.json()["id"], beta_activity.as_str());
    let beta_path = activity_path(beta, &beta_activity);

    let saved = client
        .write(
            "PUT",
            &beta_path,
            owner,
            body(1, "Fixture Festival", open_ticket()),
        )
        .await;
    assert_eq!(
        saved.status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&saved.bytes)
    );
    let saved = saved.json();
    assert_eq!(saved["revision"], 2);
    assert_eq!(saved["status"], "draft");
    assert_eq!(saved["visibility"], "private");
    // 2030-01-02 00:30 in Asia/Jakarta is 2030-01-01 17:30 UTC, and reads back unchanged.
    assert_eq!(saved["schedule"]["startsAt"], "2030-01-01T17:30:00Z");
    assert_eq!(saved["schedule"]["startsLocal"], "2030-01-02T00:30:00");
    assert_eq!(saved["schedule"]["endsAt"], "2030-01-01T20:00:00Z");
    assert_eq!(saved["schedule"]["timeZone"], "Asia/Jakarta");
    assert_eq!(saved["tickets"].as_array().unwrap().len(), 1);
    assert_eq!(saved["can"]["edit"], true);
    assert_eq!(saved["can"]["approved"], false);
    assert_eq!(saved["can"]["publish"], false);

    let photo = client
        .send(
            "PUT",
            &format!("{beta_path}/media/profile"),
            Some(owner),
            "image/png",
            PNG.to_vec(),
            true,
        )
        .await;
    assert_eq!(photo.status, StatusCode::NO_CONTENT);
    // Media is checked by its bytes, not its label, and by size.
    for (kind, content_type, bytes) in [
        (
            "banner",
            "image/png",
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
        ),
        ("banner", "image/svg+xml", b"<svg/>".to_vec()),
        ("banner", "image/jpeg", PNG.to_vec()),
    ] {
        let refused = client
            .send(
                "PUT",
                &format!("{beta_path}/media/{kind}"),
                Some(owner),
                content_type,
                bytes,
                true,
            )
            .await;
        assert_eq!(refused.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        assert_eq!(refused.key(), "error.activities.mediaUnsupported");
    }
    let mut too_big = PNG.to_vec();
    too_big.resize(store::MAX_MEDIA_BYTES + 1, 0);
    let big = client
        .send(
            "PUT",
            &format!("{beta_path}/media/banner"),
            Some(owner),
            "image/png",
            too_big,
            true,
        )
        .await;
    assert!(
        matches!(
            big.status,
            StatusCode::PAYLOAD_TOO_LARGE | StatusCode::UNSUPPORTED_MEDIA_TYPE
        ),
        "{}",
        big.status
    );
    let shown = client
        .get(&format!("{beta_path}/media/profile"), Some(owner))
        .await;
    assert_eq!(shown.status, StatusCode::OK);
    assert_eq!(shown.bytes, PNG);
    assert_eq!(shown.headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(shown.headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(shown.headers[header::CACHE_CONTROL], "private, no-store");
    let detail = client.get(&beta_path, Some(owner)).await.json();
    assert_eq!(detail["media"]["profile"], true);
    assert_eq!(detail["media"]["banner"], false);

    // The same draft is invisible everywhere else.
    let public_path = format!("/api/v1/activities/{beta_activity}");
    assert_eq!(
        client.get(&public_path, None).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .get(&format!("{public_path}/media/profile"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let public_list = client.get("/api/v1/activities", None).await;
    assert_eq!(public_list.status, StatusCode::OK);
    assert!(
        public_list.json()["activities"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // 5. Beta cannot publish, list or take payment while under review. First without the
    // grant, then even with it granted by hand: the live approval is a second gate.
    let publish_body = |revision: i64| json!({ "visibility": "public", "revision": revision });
    let denied = client
        .write(
            "POST",
            &format!("{beta_path}/publish"),
            owner,
            publish_body(1),
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    run(&pool, move |tx| {
        tx.execute(
            "INSERT INTO organizers.membership_permissions (membership_id, permission)
             SELECT m.id, 'activities.publish' FROM organizers.memberships m
             JOIN identity.user_refs u ON u.id = m.user_id
             WHERE m.organizer_id = $1::text::uuid AND u.legacy_user_id = $2",
            &[&beta, &OWNER],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    let unapproved = client
        .write(
            "POST",
            &format!("{beta_path}/publish"),
            owner,
            publish_body(1),
        )
        .await;
    assert_eq!(unapproved.status, StatusCode::FORBIDDEN);
    assert_eq!(unapproved.key(), "error.activities.approvalRequired");
    let still = client.get(&beta_path, Some(owner)).await.json();
    assert_eq!(still["status"], "draft");
    assert_eq!(
        still["publishBlockers"],
        json!(["error.activities.approvalRequired"])
    );
    assert_eq!(still["can"]["publish"], false);
    assert_eq!(
        client.get(&public_path, None).await.status,
        StatusCode::NOT_FOUND
    );

    // 6. Switching organizers carries nothing across: Alpha's Activity through Beta's URL
    // and the reverse are refused like an unknown Activity, for every action.
    let created = client
        .create(alpha, owner, "alpha-draft-1", "Alpha Showcase")
        .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let alpha_activity = created.json()["id"].as_str().unwrap().to_owned();
    let alpha_id = keep(alpha_activity.clone());
    let alpha_path = activity_path(alpha, &alpha_activity);
    let crossed = activity_path(beta, &alpha_activity);
    let unknown = activity_path(beta, "00000000-0000-4000-8000-0000000000ff");
    let malformed = activity_path(beta, "not-a-uuid");
    for path in [&crossed, &unknown, &malformed] {
        assert_eq!(
            client.get(path, Some(owner)).await.status,
            StatusCode::FORBIDDEN,
            "{path}"
        );
        assert_eq!(
            client
                .write("PUT", path, owner, body(1, "x", json!([])))
                .await
                .status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client
                .write("POST", &format!("{path}/publish"), owner, publish_body(1))
                .await
                .status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client
                .write(
                    "PUT",
                    &format!("{path}/visibility"),
                    owner,
                    json!({ "visibility": "public" }),
                )
                .await
                .status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client
                .get(&format!("{path}/media/profile"), Some(owner))
                .await
                .status,
            StatusCode::FORBIDDEN
        );
    }
    // Another account, even the owner of an approved organizer, reaches neither organizer.
    for path in [&alpha_path, &beta_path] {
        assert_eq!(
            client.get(path, Some(other)).await.status,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            client
                .write("PUT", path, other, body(1, "stolen", json!([])))
                .await
                .status,
            StatusCode::FORBIDDEN
        );
    }
    // The URL's organizer must match: Gamma's owner using Alpha's Activity under Gamma.
    assert_eq!(
        client
            .get(&activity_path(gamma, &alpha_activity), Some(other))
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    // Lists show only their own organizer.
    let own = client.get(&activities_of(beta), Some(owner)).await.json();
    assert_eq!(own["activities"].as_array().unwrap().len(), 1);
    assert_eq!(own["activities"][0]["organizerId"], beta);

    // 7. Alpha (approved): invalid input first, then a stale revision, then publication.
    let bad_zone = client
        .write("PUT", &alpha_path, owner, {
            let mut b = body(1, "Alpha Showcase", open_ticket());
            b["schedule"]["timeZone"] = json!("Mars/Olympus");
            b
        })
        .await;
    assert_eq!(
        (bad_zone.status, bad_zone.key().as_str()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "error.activities.timeZone"
        )
    );
    // A time New York skips, and one it repeats, need an exact instant.
    for ambiguous in ["2030-03-10T02:30", "2030-11-03T01:30"] {
        let rejected = client
            .write("PUT", &alpha_path, owner, {
                let mut b = body(1, "Alpha Showcase", json!([]));
                b["schedule"] = json!({ "start": ambiguous, "timeZone": "America/New_York" });
                b
            })
            .await;
        assert_eq!(rejected.key(), "error.activities.localTime", "{ambiguous}");
    }
    let end_first = client
        .write("PUT", &alpha_path, owner, {
            let mut b = body(1, "Alpha Showcase", json!([]));
            b["schedule"]["end"] = json!("2030-01-01T00:00");
            b
        })
        .await;
    assert_eq!(end_first.key(), "error.activities.endBeforeStart");
    let bad_ticket = client
        .write("PUT", &alpha_path, owner, body(1, "Alpha Showcase", json!([{
            "name": "Free", "priceIdr": -1, "quantity": 1, "saleStart": at(0), "saleEnd": at(60)
        }])))
        .await;
    assert_eq!(bad_ticket.key(), "error.activities.invalidTicket");
    let unknown_field = client
        .write("PUT", &alpha_path, owner, {
            let mut b = body(1, "Alpha Showcase", json!([]));
            b["status"] = json!("PUBLISHED");
            b
        })
        .await;
    assert_eq!(unknown_field.status, StatusCode::UNPROCESSABLE_ENTITY);
    // An exact instant settles the repeated hour.
    let exact = client
        .write("PUT", &alpha_path, owner, {
            let mut b = body(1, "Alpha Showcase", open_ticket());
            b["schedule"] =
                json!({ "start": "2030-11-03T01:30:00-04:00", "timeZone": "America/New_York" });
            b
        })
        .await;
    assert_eq!(
        exact.status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&exact.bytes)
    );
    assert_eq!(exact.json()["schedule"]["startsAt"], "2030-11-03T05:30:00Z");
    assert_eq!(exact.json()["revision"], 2);
    // The stale editor is refused, not merged.
    let stale = client
        .write("PUT", &alpha_path, owner, body(1, "Older edit", json!([])))
        .await;
    assert_eq!(
        (stale.status, stale.key().as_str()),
        (StatusCode::CONFLICT, "error.activities.stale")
    );
    let resaved = client
        .write(
            "PUT",
            &alpha_path,
            owner,
            body(2, "Alpha Showcase", open_ticket()),
        )
        .await;
    assert_eq!(resaved.status, StatusCode::OK);
    assert_eq!(
        resaved.json()["schedule"]["startsAt"],
        "2030-01-01T17:30:00Z"
    );
    client
        .send(
            "PUT",
            &format!("{alpha_path}/media/banner"),
            Some(owner),
            "image/jpeg",
            JPEG.to_vec(),
            true,
        )
        .await;

    let before = client.get(&alpha_path, Some(owner)).await.json();
    assert_eq!(before["can"]["publish"], true);
    assert_eq!(before["publishBlockers"], json!([]));
    assert_eq!(
        client
            .get(&format!("/api/v1/activities/{alpha_activity}"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // Two publish requests at once: one wins, the other sees it is no longer a draft.
    let publish_path = format!("{alpha_path}/publish");
    let seen = client.get(&alpha_path, Some(owner)).await.json()["revision"]
        .as_i64()
        .unwrap();
    // Publishing a draft the editor has not seen is refused, not published.
    let stale_publish = client
        .write("POST", &publish_path, owner, publish_body(seen - 1))
        .await;
    assert_eq!(
        (stale_publish.status, stale_publish.key().as_str()),
        (StatusCode::CONFLICT, "error.activities.stale")
    );
    let (first, second) = tokio::join!(
        client.write("POST", &publish_path, owner, publish_body(seen)),
        client.write("POST", &publish_path, owner, publish_body(seen)),
    );
    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CONFLICT]);
    let published = if first.status == StatusCode::OK {
        first
    } else {
        second
    };
    assert_eq!(published.json()["status"], "published");
    assert_eq!(published.json()["visibility"], "public");
    // A published Activity is no longer a draft to edit or upload into.
    let edit = client
        .write("PUT", &alpha_path, owner, body(4, "After", open_ticket()))
        .await;
    assert_eq!(
        (edit.status, edit.key().as_str()),
        (StatusCode::CONFLICT, "error.activities.notDraft")
    );
    let late_photo = client
        .send(
            "PUT",
            &format!("{alpha_path}/media/profile"),
            Some(owner),
            "image/png",
            PNG.to_vec(),
            true,
        )
        .await;
    assert_eq!(late_photo.status, StatusCode::CONFLICT);

    // 8. The public URL and listing show Alpha's Activity and nothing of Beta's.
    let public = client
        .get(&format!("/api/v1/activities/{alpha_activity}"), None)
        .await;
    assert_eq!(public.status, StatusCode::OK);
    assert_eq!(public.headers[header::CACHE_CONTROL], "no-store");
    let shown = public.json();
    assert_eq!(shown["name"], "Alpha Showcase");
    assert_eq!(shown["schedule"]["startsAt"], "2030-01-01T17:30:00Z");
    assert_eq!(shown["schedule"]["timeZone"], "Asia/Jakarta");
    assert_eq!(shown["media"], json!({ "profile": false, "banner": true }));
    assert_eq!(shown["tickets"][0]["onSale"], true);
    assert_eq!(shown["tickets"][0]["priceIdr"], 150000);
    let text = String::from_utf8_lossy(&public.bytes).into_owned();
    for private in [
        alpha,
        OWNER,
        "organizerId",
        "revision",
        "createdBy",
        "quantity",
    ] {
        assert!(!text.contains(private), "public body leaks {private}");
    }
    let listed = client.get("/api/v1/activities", None).await.json();
    let names: Vec<_> = listed["activities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].clone())
        .collect();
    assert_eq!(names, [json!("Alpha Showcase")]);
    let banner = client
        .get(
            &format!("/api/v1/activities/{alpha_activity}/media/banner"),
            None,
        )
        .await;
    assert_eq!(
        (banner.status, banner.bytes.as_slice()),
        (StatusCode::OK, JPEG)
    );
    assert!(
        banner.headers[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap()
            .contains("default-src 'none'")
    );
    assert_eq!(
        client
            .get(
                &format!("/api/v1/activities/{alpha_activity}/media/profile"),
                None
            )
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .get(
                &format!("/api/v1/activities/{alpha_activity}/media/avatar"),
                None
            )
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .get("/api/v1/activities/not-a-uuid", None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client.get(&public_path, None).await.status,
        StatusCode::NOT_FOUND
    );

    // 9. Unlisting and relisting; the approval is read again for each change.
    let unlist = client
        .write(
            "PUT",
            &format!("{alpha_path}/visibility"),
            owner,
            json!({ "visibility": "private" }),
        )
        .await;
    assert_eq!(unlist.status, StatusCode::OK);
    assert_eq!(unlist.json()["visibility"], "private");
    assert_eq!(
        client
            .get(&format!("/api/v1/activities/{alpha_activity}"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let relist = client
        .write(
            "PUT",
            &format!("{alpha_path}/visibility"),
            owner,
            json!({ "visibility": "public" }),
        )
        .await;
    assert_eq!(relist.status, StatusCode::OK);
    assert_eq!(
        client
            .get(&format!("/api/v1/activities/{alpha_activity}"), None)
            .await
            .status,
        StatusCode::OK
    );
    let draft_visibility = client
        .write(
            "PUT",
            &format!("{beta_path}/visibility"),
            owner,
            json!({ "visibility": "public" }),
        )
        .await;
    assert_eq!(draft_visibility.status, StatusCode::CONFLICT);
    assert_eq!(
        client
            .write(
                "PUT",
                &format!("{alpha_path}/visibility"),
                owner,
                json!({ "visibility": "everyone" })
            )
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // 10. The sale gate at its edges, against the clock the store is given.
    run(&pool, move |tx| {
        // More past events than the listing limit must not push the sellable one out.
        tx.execute(
            "INSERT INTO activities.activities
                 (id, organizer_id, name, status, visibility, scheduled_start_at, time_zone,
                  published_at, published_by)
             SELECT gen_random_uuid(), $1::text::uuid, 'Past ' || n, 'PUBLISHED', 'PUBLIC',
                    timestamptz '2020-01-01' + n * interval '1 day', 'Asia/Jakarta',
                    clock_timestamp(), 'f0205-fixture'
             FROM generate_series(1, 105) n",
            &[&gamma],
        )?;
        tx.execute(
            "INSERT INTO ticketing.ticket_types
                 (organizer_id, activity_id, position, name, price_idr, quantity,
                  sale_start_at, sale_end_at)
             SELECT organizer_id, id, 1, 'Old', 0, 1,
                    scheduled_start_at - interval '30 days', scheduled_start_at
             FROM activities.activities WHERE name LIKE 'Past %'",
            &[],
        )?;
        let now = Timestamp::now();
        assert_eq!(store::public(tx, None, now)?.len(), 1);
        let ticket_window = |tx: &kemxtri_postgres::Tx<'_>| -> (i64, i64) {
            let row = tx
                .query_one(
                    "SELECT (extract(epoch FROM sale_start_at)*1000000)::bigint,
                            (extract(epoch FROM sale_end_at)*1000000)::bigint
                     FROM ticketing.ticket_types WHERE activity_id = $1::text::uuid",
                    &[&alpha_id],
                )
                .unwrap();
            (row.get(0), row.get(1))
        };
        let (open, close) = ticket_window(tx);
        let instant = |micros: i64| Timestamp::from_microsecond(micros).unwrap();
        // The opening instant is on sale, one microsecond earlier is not.
        assert_eq!(store::public(tx, None, instant(open))?.len(), 1);
        assert!(store::public(tx, None, instant(open - 1))?.is_empty());
        // The closing instant is not on sale, one microsecond earlier is.
        assert!(store::public(tx, None, instant(close))?.is_empty());
        assert_eq!(store::public(tx, None, instant(close - 1))?.len(), 1);
        // A sale that has ended leaves the page, and the media with it.
        assert!(
            store::public_media(tx, alpha_id, store::MediaKind::Banner, instant(close))?.is_none()
        );
        Ok(())
    })
    .await
    .unwrap();

    // 11. Approval is read again on every request: a rejection removes the publish
    // grant, hides the Activity at once and blocks listing changes. The draft stays
    // private and readable to its owner.
    run(&pool, move |tx| {
        decide(tx, alpha, alpha_app, 2, "rejected");
        assert!(
            !permissions(tx, alpha, OWNER)
                .iter()
                .any(|p| p == "activities.publish")
        );
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        client
            .get(&format!("/api/v1/activities/{alpha_activity}"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert!(
        client.get("/api/v1/activities", None).await.json()["activities"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        client.get(&alpha_path, Some(owner)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        client
            .write(
                "PUT",
                &format!("{alpha_path}/visibility"),
                owner,
                json!({ "visibility": "private" })
            )
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let second_draft = client
        .create(alpha, owner, "alpha-draft-2", "Prepared while rejected")
        .await;
    assert_eq!(second_draft.status, StatusCode::CREATED);
    // The listing was withdrawn with the approval.
    assert_eq!(
        client.get(&alpha_path, Some(owner)).await.json()["visibility"],
        "private"
    );
    let approved_again = run(&pool, move |tx| {
        decide(tx, alpha, alpha_app, 3, "approved");
        Ok(permissions(tx, alpha, OWNER))
    })
    .await
    .unwrap();
    assert!(approved_again.iter().any(|p| p == "activities.publish"));
    // Approving again does not put it back on sale. The organizer lists it on purpose.
    assert_eq!(
        client
            .get(&format!("/api/v1/activities/{alpha_activity}"), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .write(
                "PUT",
                &format!("{alpha_path}/visibility"),
                owner,
                json!({ "visibility": "public" })
            )
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        client
            .get(&format!("/api/v1/activities/{alpha_activity}"), None)
            .await
            .status,
        StatusCode::OK
    );

    // 12. A membership that is revoked, or grants that are removed, stop access at once.
    run(&pool, move |tx| {
        tx.execute(
            "UPDATE organizers.memberships m SET revoked_at = clock_timestamp()
             FROM identity.user_refs u WHERE u.id = m.user_id AND u.legacy_user_id = $2
               AND m.organizer_id = $1::text::uuid",
            &[&beta, &OWNER],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(
        client.get(&beta_path, Some(owner)).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client.get(&alpha_path, Some(owner)).await.status,
        StatusCode::OK
    );
    run(&pool, move |tx| {
        tx.execute(
            "DELETE FROM organizers.membership_permissions p USING organizers.memberships m,
                 identity.user_refs u
             WHERE p.membership_id = m.id AND u.id = m.user_id AND u.legacy_user_id = $2
               AND m.organizer_id = $1::text::uuid AND p.permission = 'activities.edit'",
            &[&alpha, &OWNER],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    let no_edit = client.get(&alpha_path, Some(owner)).await.json();
    assert_eq!(no_edit["can"]["edit"], false);

    // 13. Wristband payment follows the same current approval, not the owner's draft grants.
    run(&pool, move |tx| {
        let verification = |organizer: &str| store::verification(tx, organizer).unwrap();
        assert!(verification(alpha).is_some_and(|v| v.approved));
        assert!(verification(beta).is_some_and(|v| !v.approved));
        assert!(verification(gamma).is_some_and(|v| v.approved));
        assert!(verification("00000000-0000-4000-8000-0000000000fe").is_none());
        assert!(matches!(
            store::verification(tx, "not-a-uuid"),
            Err(CommandError::Forbidden { .. })
        ));
        Ok(())
    })
    .await
    .unwrap();

    // The owner's draft grants are written in three places (the domain constant, the SQL
    // backfill function, and the organizer module's starting grants). They must agree.
    run(&pool, move |tx| {
        let sql: Vec<String> = tx
            .query_one("SELECT activities.owner_draft_permissions()", &[])?
            .get(0);
        let mut sql = sql;
        sql.sort();
        let mut domain: Vec<String> = kemxtri_activities::permission::OWNER_DRAFT
            .iter()
            .map(|p| p.to_string())
            .collect();
        domain.sort();
        assert_eq!(sql, domain);
        assert!(
            domain
                .iter()
                .all(|grant| OWNER_PERMISSIONS.contains(&grant.as_str()))
        );
        Ok(())
    })
    .await
    .unwrap();

    // 14. The migration, its audit trail and the data kept.
    assert!(
        count(
            &pool,
            "SELECT count(*) FROM audit.audit_logs WHERE action = 'update'
               AND target_type = 'activities.activities' AND reason = 'activity_publish'
               AND actor_id = 'f0205-owner'"
        )
        .await
            >= 1
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM activities.activities WHERE status = 'PUBLISHED' AND visibility = 'PRIVATE' AND name = ''").await,
        0
    );
    // The pool's connections close on a blocking thread, not inside the runtime.
    tokio::task::spawn_blocking(move || drop((client, pool)))
        .await
        .unwrap();
}
