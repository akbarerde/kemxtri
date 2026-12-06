//! F01-09 acceptance against a fresh PostgreSQL with synthetic data and a fake provider.
//! Set `KEMXTRI_F01_09_DATABASE_URL` to an empty disposable database.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use kemxtri_api::{
    maintenance,
    notifications::{self, Route},
    resend::{SendRequest, SendResponse, Transport, TransportFailure},
    rpc::Role,
    services::users,
};
use kemxtri_postgres::{Pool, error::CommandError, migrate, run};
use serde_json::json;
use sha2::Sha256;
use tower::ServiceExt;

const SECRET: &str = "whsec_c3ludGhldGljLXNpZ25pbmctc2VjcmV0LWZvci10ZXN0cw==";
const PROVIDER_ID: &str = "11111111-1111-4111-8111-111111111111";
const SECOND_PROVIDER_ID: &str = "33333333-3333-4333-8333-333333333333";
const THIRD_PROVIDER_ID: &str = "44444444-4444-4444-8444-444444444444";
const FOURTH_PROVIDER_ID: &str = "55555555-5555-4555-8555-555555555555";
const FIFTH_PROVIDER_ID: &str = "66666666-6666-4666-8666-666666666666";
const INVITEE: &str = "ada@example.test";

#[derive(Default)]
struct Provider {
    replies: VecDeque<Result<(u16, serde_json::Value), ()>>,
    requests: Vec<(String, String)>,
}

impl Transport for Provider {
    fn post_email(&mut self, request: SendRequest<'_>) -> Result<SendResponse, TransportFailure> {
        self.requests
            .push((request.idempotency_key.into(), request.payload.into()));
        match self.replies.pop_front().expect("unexpected provider call") {
            Ok((status_code, body)) => Ok(SendResponse {
                status_code,
                retry_after_seconds: None,
                body,
            }),
            Err(()) => Err(TransportFailure),
        }
    }
}

fn accepted(id: &str) -> Result<(u16, serde_json::Value), ()> {
    Ok((200, json!({"id": id})))
}

async fn sql_text(pool: &Pool, query: &str) -> String {
    let query = query.to_owned();
    run(pool, move |tx| {
        Ok(tx.query_one(&query, &[])?.get::<_, String>(0))
    })
    .await
    .unwrap()
}

async fn invite(pool: &Pool, address: &'static str) {
    run(pool, move |tx| {
        let actor = kemxtri_api::rpc::Actor {
            user_id: "fixture-owner".into(),
            kind: kemxtri_api::rpc::UserKind::Internal,
            role: Some(Role::Owner),
            device_id: None,
            name: "Fixture Owner".into(),
            email: "owner@example.test".into(),
        };
        users::invite(tx, &actor, address, "Ada", Role::Staff)?;
        Ok(())
    })
    .await
    .unwrap();
}

async fn make_due(pool: &Pool) {
    run(pool, |tx| {
        tx.execute(
            "UPDATE system.jobs SET available_at = clock_timestamp()
             WHERE consumer = 'notifications.email' AND state = 'pending'",
            &[],
        )?;
        Ok(())
    })
    .await
    .unwrap();
}

fn event(kind: &str, created_at: &str) -> String {
    json!({"type": kind, "created_at": created_at, "data": {"email_id": PROVIDER_ID}}).to_string()
}

async fn webhook(pool: &Pool, delivery: &str, body: &str, signature: Option<&str>) -> StatusCode {
    let timestamp = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs())
    .to_string();
    let key = STANDARD
        .decode(SECRET.strip_prefix("whsec_").unwrap())
        .unwrap();
    let mut mac = Hmac::<Sha256>::new_from_slice(&key).unwrap();
    mac.update(format!("{delivery}.{timestamp}.{body}").as_bytes());
    let signed = STANDARD.encode(mac.finalize().into_bytes());
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/webhooks/resend")
        .header("svix-id", delivery)
        .header("svix-timestamp", timestamp)
        .header(
            "svix-signature",
            signature.map_or(format!("v1,{signed}"), str::to_owned),
        )
        .body(Body::from(body.to_owned()))
        .unwrap();
    notifications::webhook_router_with(pool.clone(), Some(SECRET))
        .unwrap()
        .oneshot(request)
        .await
        .unwrap()
        .status()
}

#[tokio::test]
#[ignore = "requires KEMXTRI_F01_09_DATABASE_URL pointing to a fresh disposable PostgreSQL 17 database"]
async fn one_notification_is_sent_once_and_its_status_is_traceable() {
    let pool = tokio::task::spawn_blocking(|| {
        let pool = Pool::connect(&std::env::var("KEMXTRI_F01_09_DATABASE_URL").unwrap()).unwrap();
        migrate(&pool, &maintenance::migrations()).unwrap();
        pool
    })
    .await
    .unwrap();
    let provider = Arc::new(Mutex::new(Provider::default()));
    let route = Route::Resend {
        from: "KEMXTRI <noreply@example.test>".to_owned(),
        transport: Arc::clone(&provider),
    };
    let replies = |list: Vec<Result<(u16, serde_json::Value), ()>>| {
        provider.lock().unwrap().replies = list.into();
    };

    // Queued with the invitation and nowhere else: no address or link leaves the delivery row.
    invite(&pool, INVITEE).await;
    assert_eq!(
        sql_text(&pool, "SELECT state FROM notifications.deliveries").await,
        "queued"
    );
    assert_eq!(
        sql_text(&pool, "SELECT count(*)::text FROM system.jobs WHERE consumer = 'notifications.email' AND state = 'pending'").await,
        "1"
    );
    assert_eq!(
        sql_text(&pool, "SELECT count(*)::text FROM system.outbox_events WHERE data::text ~ '@|token|reset-password' OR aggregate_id ~ '@'").await,
        "0"
    );

    // A transport failure keeps the delivery queued. The retry reuses the identity and payload.
    replies(vec![Err(()), accepted(PROVIDER_ID)]);
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(
        sql_text(
            &pool,
            "SELECT state || ':' || attempts || ':' || may_have_sent FROM notifications.deliveries"
        )
        .await,
        "queued:1:true"
    );
    make_due(&pool).await;
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert!(!notifications::send_next(&pool, &route).await.unwrap());
    {
        let provider = provider.lock().unwrap();
        assert_eq!(provider.requests.len(), 2);
        assert_eq!(provider.requests[0], provider.requests[1]);
        assert!(provider.requests[0].0.starts_with("kemxtri-email/"));
        assert!(provider.requests[0].1.contains(INVITEE));
    }
    assert_eq!(
        sql_text(&pool, "SELECT state || ':' || provider_id::text || ':' || (recipient IS NULL AND link IS NULL AND display_name IS NULL) FROM notifications.deliveries").await,
        format!("accepted:{PROVIDER_ID}:true")
    );
    assert_eq!(
        sql_text(&pool, "SELECT count(*)::text FROM system.jobs WHERE consumer = 'notifications.email' AND state = 'succeeded'").await,
        "1"
    );

    // Authenticated provider events project the status once, even when replayed or out of order.
    let delivered = event("email.delivered", "2026-12-06T10:00:05.000Z");
    assert_eq!(
        webhook(&pool, "msg_1", &delivered, Some("v1,AAAA")).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        webhook(&pool, "msg_1", &delivered, None).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        webhook(&pool, "msg_1", &delivered, None).await,
        StatusCode::NO_CONTENT
    );
    let opened = event("email.opened", "2026-12-06T10:00:06.000Z");
    assert_eq!(
        webhook(&pool, "msg_2", &opened, None).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        sql_text(
            &pool,
            "SELECT count(*)::text FROM system.inbox_events WHERE source = 'resend'"
        )
        .await,
        "1"
    );
    assert!(notifications::apply_next(&pool).await.unwrap());
    assert!(!notifications::apply_next(&pool).await.unwrap());
    assert_eq!(
        sql_text(&pool, "SELECT state FROM notifications.deliveries").await,
        "delivered"
    );
    let earlier = event("email.delivery_delayed", "2026-12-06T10:00:01.000Z");
    assert_eq!(
        webhook(&pool, "msg_3", &earlier, None).await,
        StatusCode::NO_CONTENT
    );
    assert!(notifications::apply_next(&pool).await.unwrap());
    assert_eq!(
        sql_text(&pool, "SELECT state FROM notifications.deliveries").await,
        "delivered"
    );

    // Reissuing the invitation supersedes the older email: only the newest challenge is sent.
    invite(&pool, INVITEE).await;
    invite(&pool, INVITEE).await;
    replies(vec![accepted(SECOND_PROVIDER_ID)]);
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(provider.lock().unwrap().requests.len(), 3);
    assert_eq!(
        sql_text(
            &pool,
            "SELECT string_agg(state, ',' ORDER BY created_at) FROM notifications.deliveries"
        )
        .await,
        "delivered,superseded,accepted"
    );

    // A rolled-back operation leaves no email and no job.
    let before = sql_text(&pool, "SELECT count(*)::text FROM system.jobs").await;
    let rolled_back = run(&pool, |tx| {
        let actor = kemxtri_api::rpc::Actor {
            user_id: "fixture-owner".into(),
            kind: kemxtri_api::rpc::UserKind::Internal,
            role: Some(Role::Owner),
            device_id: None,
            name: "Fixture Owner".into(),
            email: "owner@example.test".into(),
        };
        users::invite(tx, &actor, "grace@example.test", "Grace", Role::Staff)?;
        Err::<(), _>(CommandError::database("fixture rollback"))
    })
    .await;
    assert!(rolled_back.is_err());
    assert_eq!(
        sql_text(&pool, "SELECT count(*)::text FROM system.jobs").await,
        before
    );

    // A queued email keeps its frozen template revision: a different one needs review.
    invite(&pool, "linus@example.test").await;
    run(&pool, |tx| {
        tx.execute(
            "UPDATE notifications.deliveries SET template_version = 2 WHERE state = 'queued'",
            &[],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(provider.lock().unwrap().requests.len(), 3);
    assert_eq!(
        sql_text(
            &pool,
            "SELECT state FROM notifications.deliveries WHERE template_version = 2"
        )
        .await,
        "review"
    );

    let sent = || provider.lock().unwrap().requests.len();

    // A refusal of our key or sender holds the email, with its content, until it is fixed.
    invite(&pool, "ken@example.test").await;
    let base = sent();
    replies(vec![Ok((401, json!({"name": "restricted_api_key"})))]);
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(
        sql_text(&pool, "SELECT state || ':' || (recipient IS NOT NULL) FROM notifications.deliveries ORDER BY created_at DESC LIMIT 1").await,
        "queued:true"
    );
    make_due(&pool).await;
    replies(vec![accepted(THIRD_PROVIDER_ID)]);
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(sent(), base + 2);
    {
        let provider = provider.lock().unwrap();
        assert_eq!(provider.requests[base], provider.requests[base + 1]);
    }

    // Retries stop for review with an unknown outcome only after the safety budget.
    invite(&pool, "barbara@example.test").await;
    for _ in 0..notifications::MAX_ATTEMPTS {
        replies(vec![Err(())]);
        make_due(&pool).await;
        assert!(notifications::send_next(&pool, &route).await.unwrap());
    }
    assert_eq!(
        sql_text(&pool, &format!("SELECT d.state || ':' || j.state::text || ':' || j.failure::text FROM notifications.deliveries d JOIN system.outbox_events e ON e.aggregate_id = d.id::text JOIN system.jobs j ON j.outbox_id = e.id WHERE d.attempts = {}", notifications::MAX_ATTEMPTS)).await,
        "review:failed:provider_outcome_unknown"
    );

    // The Core sends only while it owns the challenge: nothing goes out once an identity
    // provider linked the account, the account is disabled, or the link was used or expired.
    let before_gate = sent();
    for (address, change) in [
        (
            "oidc@example.test",
            "UPDATE accounts.users SET oidc_issuer = 'https://idp.example.test', oidc_subject = 'synthetic-subject' WHERE email = 'oidc@example.test'",
        ),
        (
            "disabled@example.test",
            "UPDATE accounts.users SET disabled = TRUE WHERE email = 'disabled@example.test'",
        ),
        (
            "used@example.test",
            "DELETE FROM accounts.links WHERE user_id = (SELECT id FROM accounts.users WHERE email = 'used@example.test')",
        ),
        (
            "stale@example.test",
            "UPDATE accounts.links SET expires_at = now() - interval '1 minute' WHERE user_id = (SELECT id FROM accounts.users WHERE email = 'stale@example.test')",
        ),
    ] {
        invite(&pool, address).await;
        run(&pool, move |tx| {
            tx.batch(change)?;
            Ok(())
        })
        .await
        .unwrap();
        assert!(notifications::send_next(&pool, &route).await.unwrap());
        assert_eq!(
            sql_text(&pool, "SELECT state || ':' || (recipient IS NULL AND link IS NULL) FROM notifications.deliveries ORDER BY created_at DESC LIMIT 1").await,
            "superseded:true",
            "{address}"
        );
    }
    assert_eq!(sent(), before_gate);

    // A Worker that dies after marking the send loses its lease. The reclaim sends the same
    // payload under the same key, and the provider's one ID is stored once.
    invite(&pool, "lease@example.test").await;
    let base = sent();
    replies(vec![Err(())]);
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    run(&pool, |tx| {
        tx.execute(
            "UPDATE system.jobs SET state = 'leased', lease_token = gen_random_uuid(),
                 lease_until = clock_timestamp() - interval '1 second'
             WHERE consumer = 'notifications.email' AND state = 'pending'",
            &[],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    replies(vec![accepted(FOURTH_PROVIDER_ID)]);
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(sent(), base + 2);
    {
        let provider = provider.lock().unwrap();
        assert_eq!(provider.requests[base], provider.requests[base + 1]);
    }
    assert_eq!(
        sql_text(&pool, "SELECT state || ':' || provider_id::text FROM notifications.deliveries ORDER BY created_at DESC LIMIT 1").await,
        format!("accepted:{FOURTH_PROVIDER_ID}")
    );

    // Two Workers claiming at once still send one request for one email.
    invite(&pool, "race@example.test").await;
    let base = sent();
    replies(vec![accepted(FIFTH_PROVIDER_ID)]);
    let (first, second) = tokio::join!(
        notifications::send_next(&pool, &route),
        notifications::send_next(&pool, &route)
    );
    assert_eq!(
        [first.unwrap(), second.unwrap()]
            .iter()
            .filter(|claimed| **claimed)
            .count(),
        1
    );
    assert_eq!(sent(), base + 1);

    // An email still queued after its challenge expired loses its content without a request.
    invite(&pool, "late@example.test").await;
    run(&pool, |tx| {
        tx.execute(
            "UPDATE notifications.deliveries SET expires_at = now() - interval '1 minute' WHERE state = 'queued'",
            &[],
        )?;
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(notifications::sweep_expired(&pool).await.unwrap(), 1);
    let base = sent();
    assert!(notifications::send_next(&pool, &route).await.unwrap());
    assert_eq!(sent(), base);
    assert_eq!(
        sql_text(&pool, "SELECT state || ':' || (recipient IS NULL AND link IS NULL) FROM notifications.deliveries ORDER BY created_at DESC LIMIT 1").await,
        "expired:true"
    );

    // Without a provider the Worker neither sends nor keeps the mail content.
    invite(&pool, "edsger@example.test").await;
    let local = Route::<Provider>::Local;
    assert!(notifications::send_next(&pool, &local).await.unwrap());
    assert_eq!(
        sql_text(
            &pool,
            "SELECT state FROM notifications.deliveries ORDER BY created_at DESC LIMIT 1"
        )
        .await,
        "unconfigured"
    );
    assert_eq!(sent(), base);
    assert_eq!(
        sql_text(&pool, "SELECT count(*)::text FROM notifications.deliveries WHERE state <> 'queued' AND (recipient IS NOT NULL OR link IS NOT NULL OR display_name IS NOT NULL)").await,
        "0"
    );

    // Owners trace a delivery by state and reference. Staff and signed-out callers cannot.
    let owner_token = kemxtri_api::auth::token();
    let staff_token = kemxtri_api::auth::token();
    let sessions = [
        ("lookup-owner", "owner", owner_token.clone()),
        ("lookup-staff", "staff", staff_token.clone()),
    ];
    run(&pool, move |tx| {
        for (id, role, token) in &sessions {
            tx.execute(
                "INSERT INTO accounts.users (id, email, name, password, verified, kind, role)
                 VALUES ($1, $1 || '@example.test', $1, 'synthetic', TRUE, 'internal', $2)",
                &[id, role],
            )?;
            tx.execute(
                "INSERT INTO accounts.sessions (token_hash, user_id, expires_at)
                 VALUES ($1, $2, now() + interval '1 day')",
                &[&kemxtri_api::auth::digest(token), id],
            )?;
        }
        Ok(())
    })
    .await
    .unwrap();
    let get = |path: String, token: Option<String>| {
        let router = notifications::operations(pool.clone());
        async move {
            let mut request = Request::builder().uri(path);
            if let Some(token) = token {
                request = request.header("authorization", format!("Bearer {token}"));
            }
            let response = router
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let body = axum::body::to_bytes(response.into_body(), 1 << 20)
                .await
                .unwrap();
            (status, body)
        }
    };
    let delivered_id = sql_text(
        &pool,
        "SELECT id::text FROM notifications.deliveries WHERE state = 'delivered'",
    )
    .await;
    let found = get(
        format!("/api/v1/operations/notifications/{delivered_id}"),
        Some(owner_token.clone()),
    )
    .await;
    assert_eq!(found.0, StatusCode::OK);
    let found: serde_json::Value = serde_json::from_slice(&found.1).unwrap();
    assert_eq!(found["state"], "delivered");
    assert_eq!(found["providerId"], PROVIDER_ID);
    assert_eq!(found["kind"], "internal-invitation");
    let listed = get(
        "/api/v1/operations/notifications?state=delivered".into(),
        Some(owner_token.clone()),
    )
    .await;
    assert_eq!(listed.0, StatusCode::OK);
    let listed: serde_json::Value = serde_json::from_slice(&listed.1).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["reference"], delivered_id.as_str());
    assert!(!listed.to_string().contains('@'));
    let unknown = "/api/v1/operations/notifications/22222222-2222-4222-8222-222222222222";
    assert_eq!(
        get(unknown.into(), Some(owner_token)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get(unknown.into(), Some(staff_token)).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(get(unknown.into(), None).await.0, StatusCode::UNAUTHORIZED);

    // Closing the pool blocks, so it must not happen on an async worker thread.
    tokio::task::spawn_blocking(move || drop(pool))
        .await
        .unwrap();
}
