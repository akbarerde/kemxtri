use std::collections::VecDeque;

use kemxtri_api::resend::{
    Delivery, DeliveryStatus, LegacyTemplate, Locale, PreparedEmail, PreviousAttempts,
    RenderedEmail, RetryReason, SendOutcome, SendRequest, SendResponse, Transport,
    TransportFailure,
};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Default)]
struct FixtureTransport {
    replies: VecDeque<Value>,
    requests: Vec<(String, String)>,
}

impl Transport for FixtureTransport {
    fn post_email(&mut self, request: SendRequest<'_>) -> Result<SendResponse, TransportFailure> {
        self.requests
            .push((request.idempotency_key.into(), request.payload.into()));
        let reply = self.replies.pop_front().expect("unexpected provider call");
        let Some(status) = reply["status"].as_u64() else {
            assert_eq!(reply["transport"], "timeout_after_acceptance");
            return Err(TransportFailure);
        };
        Ok(SendResponse {
            status_code: u16::try_from(status).unwrap(),
            retry_after_seconds: reply["headers"]["retry-after"]
                .as_str()
                .and_then(|value| value.parse().ok()),
            body: reply["body"].clone(),
        })
    }
}

fn retry(reason: RetryReason, after_seconds: Option<u64>) -> SendOutcome {
    SendOutcome::Retry {
        reason,
        after_seconds,
    }
}

#[test]
fn a_refused_key_or_sender_is_a_configuration_retry() {
    for (status, body) in [
        (401, json!({"name": "restricted_api_key"})),
        (403, json!({"name": "invalid_api_key"})),
        (422, json!({"name": "invalid_from_address"})),
    ] {
        let mut transport = FixtureTransport::default();
        transport
            .replies
            .push_back(json!({"status": status, "body": body}));
        let email = PreparedEmail::new(
            Uuid::from_u128(2),
            "noreply@example.test",
            "recipient@example.test",
            LegacyTemplate::PasswordReset(Locale::English).render("http://localhost/x", "Name"),
            Some(3600),
        );
        let report = email.send(&mut transport, 0, 1, None);
        assert_eq!(report.outcome, retry(RetryReason::Configuration, None));
    }
    // Other 422 reasons are the request's fault and stay rejected.
    let mut transport = FixtureTransport::default();
    transport
        .replies
        .push_back(json!({"status": 422, "body": {"name": "validation_error"}}));
    let email = PreparedEmail::new(
        Uuid::from_u128(3),
        "noreply@example.test",
        "recipient@example.test",
        LegacyTemplate::PasswordReset(Locale::English).render("http://localhost/x", "Name"),
        Some(3600),
    );
    assert_eq!(
        email.send(&mut transport, 0, 1, None).outcome,
        SendOutcome::Rejected(422)
    );
}

#[test]
fn the_key_window_only_matters_after_a_request_may_have_been_accepted() {
    let email = PreparedEmail::new(
        Uuid::from_u128(4),
        "noreply@example.test",
        "recipient@example.test",
        LegacyTemplate::InternalInvitation.render("http://localhost/x", "Name"),
        Some(10 * 86400),
    );
    let provider_id = Uuid::from_u128(5);
    let two_days = 2 * 86400;
    // Only refusals so far (a bad key): nothing can have been sent, so retry freely.
    let mut transport = FixtureTransport::default();
    transport
        .replies
        .push_back(json!({"status": 200, "body": {"id": provider_id.to_string()}}));
    let held = Some(PreviousAttempts {
        first_at_seconds: 0,
        may_have_sent: false,
    });
    assert_eq!(
        email.send(&mut transport, two_days, 40, held).outcome,
        SendOutcome::Accepted(provider_id)
    );
    // An unknown outcome older than the key window needs reconciliation, not a resend.
    let mut transport = FixtureTransport::default();
    let unknown = Some(PreviousAttempts {
        first_at_seconds: 0,
        may_have_sent: true,
    });
    assert_eq!(
        email.send(&mut transport, two_days, 40, unknown).outcome,
        SendOutcome::Reconcile
    );
    assert!(transport.requests.is_empty());
}

#[test]
fn resend_adapter_contract() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/contract/resend-notifications.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 15);
    let provider_id = fixture["provider_email_id"]
        .as_str()
        .unwrap()
        .parse::<Uuid>()
        .unwrap();
    let recipient = fixture["recipient"].as_str().unwrap();
    let reset_link = fixture["sensitive_examples"]["legacy_link"]
        .as_str()
        .unwrap();
    let verification_link = reset_link.replace("/reset-password", "/api/auth/verify-email");
    let send_from = "noreply@example.test";
    let notification_id = Uuid::from_u128(1);
    let prepare = |template: LegacyTemplate, link: &str, expiry| {
        PreparedEmail::new(
            notification_id,
            send_from,
            recipient,
            template.render(link, "Fixture User"),
            expiry,
        )
    };
    let verify = prepare(
        LegacyTemplate::Verification(Locale::Indonesian),
        &verification_link,
        Some(3600),
    );
    let invite = prepare(LegacyTemplate::InternalInvitation, reset_link, Some(604800));
    let reset = prepare(
        LegacyTemplate::PasswordReset(Locale::Indonesian),
        reset_link,
        Some(3600),
    );
    let accept = json!({"status": 200, "body": {"id": provider_id.to_string()}});

    for (kind, template, locale, link) in [
        (
            "verification",
            LegacyTemplate::Verification(Locale::Indonesian),
            "id",
            verification_link.as_str(),
        ),
        (
            "verification",
            LegacyTemplate::Verification(Locale::English),
            "en",
            verification_link.as_str(),
        ),
        (
            "password_reset",
            LegacyTemplate::PasswordReset(Locale::Indonesian),
            "id",
            reset_link,
        ),
        (
            "password_reset",
            LegacyTemplate::PasswordReset(Locale::English),
            "en",
            reset_link,
        ),
        (
            "internal_invitation",
            LegacyTemplate::InternalInvitation,
            "id-en",
            reset_link,
        ),
    ] {
        let expected = &fixture["legacy_templates"][kind];
        let rendered = template.render(link, "Fixture User");
        assert_eq!(
            rendered.version,
            expected["version"].as_u64().unwrap() as u16
        );
        assert_eq!(
            rendered.subject,
            expected["subjects"][locale].as_str().unwrap()
        );
        assert!(rendered.text.contains(link));
        assert!(link.contains(expected["link_path"].as_str().unwrap()));
    }

    let sent = SendOutcome::Accepted(provider_id);
    let inside = Some(PreviousAttempts {
        first_at_seconds: 0,
        may_have_sent: true,
    });
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let expected = &case["expected"];
        let mut transport = FixtureTransport {
            replies: case["responses"]
                .as_array()
                .into_iter()
                .flatten()
                .cloned()
                .collect(),
            ..Default::default()
        };
        match id {
            "N01" | "N02" => {
                // Database restart and RPC replay are exercised when wired to the outbox.
                let email = if id == "N01" { &verify } else { &invite };
                transport.replies.push_back(accept.clone());
                let result = email.send(&mut transport, 0, 1, None);
                assert_eq!(result.outcome, sent);
                assert_eq!(result.template_version, 1);
                assert_eq!(
                    transport.requests.len(),
                    expected["provider_messages"].as_u64().unwrap() as usize
                );
                let (key, wire_body) = &transport.requests[0];
                assert_eq!(key, &format!("kemxtri-email/{notification_id}"));
                let body: Value = serde_json::from_str(wire_body).unwrap();
                assert_eq!(body["to"], json!([recipient]));
                assert_eq!(body["from"], send_from);
            }
            "N03" => {
                let first = verify.send(&mut transport, 0, 1, None);
                assert_eq!(first.outcome, retry(RetryReason::Transport, None));
                let mut next_template = LegacyTemplate::Verification(Locale::English)
                    .render(&verification_link, "Fixture User");
                next_template.version = 2;
                let next = PreparedEmail::new(
                    notification_id,
                    send_from,
                    recipient,
                    next_template,
                    Some(3600),
                );
                assert!(next.snapshot() != verify.snapshot());
                let reloaded = PreparedEmail::from_snapshot(
                    notification_id,
                    first.template_version,
                    verify.snapshot().into(),
                    Some(3600),
                );
                assert_eq!(reloaded.send(&mut transport, 12, 2, inside).outcome, sent);
                assert_eq!(transport.requests[0], transport.requests[1]);
                assert_eq!(
                    first.template_version,
                    expected["template_version"].as_u64().unwrap() as u16
                );
            }
            "N04" => {
                assert_eq!(
                    verify.send(&mut transport, 0, 1, None).outcome,
                    retry(RetryReason::Concurrent, None)
                );
                assert_eq!(verify.send(&mut transport, 12, 2, inside).outcome, sent);
                assert_eq!(transport.requests[0], transport.requests[1]);
            }
            "N05" => {
                assert_eq!(
                    verify.send(&mut transport, 12, 2, inside).outcome,
                    SendOutcome::PayloadConflict
                );
            }
            "N06" => {
                let after = expected["not_before_seconds_after_rate_limit"]
                    .as_u64()
                    .unwrap();
                assert_eq!(
                    verify.send(&mut transport, 0, 1, None).outcome,
                    retry(RetryReason::RateLimited, Some(after))
                );
                assert_eq!(
                    verify.send(&mut transport, after, 2, inside).outcome,
                    retry(RetryReason::ProviderUnavailable, None)
                );
                assert_eq!(
                    verify.send(&mut transport, after + 10, 3, inside).outcome,
                    sent
                );
                assert!(transport.requests.windows(2).all(|pair| pair[0] == pair[1]));
            }
            "N07" => {
                assert_eq!(
                    invite.send(&mut transport, 86400, 2, inside).outcome,
                    SendOutcome::Reconcile
                );
                assert!(transport.requests.is_empty());
                assert_eq!(
                    invite.send(&mut transport, 30, 2, None).outcome,
                    SendOutcome::Reconcile
                );
            }
            "N08" | "N10" => {
                let mut status = Delivery::accepted(provider_id);
                assert_eq!(status.status, DeliveryStatus::Accepted);
                let mut transitions = Vec::new();
                for webhook in case["webhooks"].as_array().unwrap() {
                    // Fixture instants use the same UTC minute. The inbox normalizes real times.
                    let seconds = &webhook["created_at"].as_str().unwrap()[17..19];
                    let changed = status.apply_verified(
                        provider_id,
                        webhook["type"].as_str().unwrap(),
                        seconds.parse::<i64>().unwrap() * 1000,
                    );
                    if changed {
                        transitions.push(status.status);
                    }
                }
                let expected_status = if expected["status"] == "delivered" {
                    DeliveryStatus::Delivered
                } else {
                    DeliveryStatus::Bounced
                };
                assert_eq!(status.status, expected_status);
                if id == "N08" {
                    assert_eq!(transitions, [DeliveryStatus::Delivered]);
                } else {
                    assert_eq!(
                        transitions,
                        [DeliveryStatus::Delayed, DeliveryStatus::Bounced]
                    );
                }
                assert!(!status.apply_verified(Uuid::nil(), "email.delivered", 30000));
                assert!(!status.apply_verified(provider_id, "email.sent", 30000));
            }
            "N09" | "N12" => {} // The inbox verifies signatures and Identity chooses the sender.
            "N11" => {
                let forbidden = expected["forbidden_fragments"].as_array().unwrap();
                let raw = forbidden
                    .iter()
                    .map(|value| value.as_str().unwrap())
                    .collect::<Vec<_>>()
                    .join(" ");
                transport.replies.extend([
                    json!({"status": 400, "body": {"message": raw}}),
                    json!({"status": 200, "body": {"id": raw}}),
                    accept.clone(),
                ]);
                for outcome in [
                    SendOutcome::Rejected(400),
                    retry(RetryReason::MissingProviderId, None),
                    sent,
                ] {
                    let report = reset.send(&mut transport, 0, 1, None);
                    assert_eq!(report.outcome, outcome);
                    let output = format!("{report:?}");
                    assert!(
                        forbidden
                            .iter()
                            .all(|secret| !output.contains(secret.as_str().unwrap()))
                    );
                }
            }
            "N13" => {
                let code = fixture["sensitive_examples"]["receipt_code"]
                    .as_str()
                    .unwrap();
                let receipt = |id| {
                    PreparedEmail::new(
                        id,
                        send_from,
                        recipient,
                        RenderedEmail {
                            version: 1,
                            subject: "Fixture receipt".into(),
                            text: code.into(),
                        },
                        Some(3600),
                    )
                };
                let old = receipt(Uuid::from_u128(2));
                let new = receipt(Uuid::from_u128(3));
                assert_ne!(old.idempotency_key(), new.idempotency_key());
                transport.replies.extend([accept.clone(), accept.clone()]);
                assert_eq!(new.send(&mut transport, 15, 1, None).outcome, sent);
                assert_eq!(new.send(&mut transport, 30, 2, inside).outcome, sent);
                assert_eq!(transport.requests[0], transport.requests[1]);
            }
            "N15" => {
                // Domain code chooses which events are active and assigns durable delivery IDs.
                let count = expected["jobs"].as_u64().unwrap();
                for index in 0..count {
                    let id = Uuid::from_u128(u128::from(index) + 2);
                    let message = RenderedEmail {
                        version: 1,
                        subject: "Fixture notification".into(),
                        text: "Fixture body".into(),
                    };
                    let email = PreparedEmail::new(id, send_from, recipient, message, None);
                    for (attempt, previous) in [(1, None), (2, inside)] {
                        transport.replies.push_back(accept.clone());
                        assert_eq!(
                            email.send(&mut transport, 15, attempt, previous).outcome,
                            sent
                        );
                    }
                }
                let (pairs, remainder) = transport.requests.as_chunks::<2>();
                assert!(remainder.is_empty());
                for pair in pairs {
                    assert_eq!(pair[0], pair[1]);
                }
                assert_eq!(
                    pairs
                        .iter()
                        .map(|pair| &pair[0].0)
                        .collect::<std::collections::HashSet<_>>()
                        .len(),
                    count as usize,
                );
            }
            "N14" => {
                assert_eq!(
                    reset.send(&mut transport, 3600, 1, None).outcome,
                    SendOutcome::Expired
                );
                assert_eq!(
                    reset.send(&mut transport, 3600, 2, inside).outcome,
                    SendOutcome::Reconcile
                );
                assert!(transport.requests.is_empty());
            }
            _ => panic!("unmapped fixture {id}"),
        }
        assert!(transport.replies.is_empty(), "unused replies in {id}");
    }
}
