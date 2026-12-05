use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::StatusCode,
    routing::post,
};
use kemxtri_postgres::{Pool, run};
use serde::Deserialize;
use serde_json::{Number, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

use crate::{config::optional, durable::XENDIT_CAPTURE, xendit_lookup::capture_amount};

#[derive(Clone)]
struct Xendit {
    pool: Pool,
    business: String,
    token_digest: [u8; 32],
}

pub fn router(pool: Pool) -> Router {
    let account = optional("XENDIT_BUSINESS_ID")
        .zip(optional("XENDIT_CALLBACK_TOKEN"))
        .map(|(business, token)| Xendit {
            pool,
            business,
            token_digest: Sha256::digest(token.as_bytes()).into(),
        });
    Router::new()
        .route("/v1/webhooks/xendit", post(payment_capture))
        .route("/api/v1/webhooks/xendit", post(payment_capture))
        .with_state(account)
}

#[derive(Deserialize)]
struct Notification {
    event: String,
    business_id: String,
    data: Payment,
}

#[derive(Deserialize)]
struct Payment {
    business_id: String,
    payment_id: String,
    reference_id: String,
    payment_request_id: String,
    currency: String,
    status: String,
    captures: Vec<Capture>,
}

#[derive(Deserialize)]
struct Capture {
    capture_id: String,
    capture_timestamp: String,
    #[serde(deserialize_with = "capture_amount")]
    capture_amount: Number,
}

fn valid_reference(value: &str) -> bool {
    !value.is_empty() && value.len() <= 255 && !value.chars().any(char::is_control)
}

async fn payment_capture(State(account): State<Option<Xendit>>, request: Request) -> StatusCode {
    let Some(account) = account else {
        return StatusCode::NOT_FOUND;
    };
    let mut tokens = request.headers().get_all("x-callback-token").iter();
    let Some(token) = tokens.next() else {
        return StatusCode::UNAUTHORIZED;
    };
    let supplied: [u8; 32] = Sha256::digest(token.as_bytes()).into();
    if tokens.next().is_some() || !bool::from(supplied.ct_eq(&account.token_digest)) {
        return StatusCode::UNAUTHORIZED;
    }
    let Ok(body) = to_bytes(request.into_body(), 64 * 1024).await else {
        return StatusCode::PAYLOAD_TOO_LARGE;
    };
    let Ok(message) = serde_json::from_slice::<Notification>(&body) else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    let payment = message.data;
    if message.business_id != account.business || payment.business_id != account.business {
        return StatusCode::FORBIDDEN;
    }
    if message.event != "payment.capture"
        || payment.status != "SUCCEEDED"
        || payment.currency != "IDR"
        || payment.captures.is_empty()
        || ![
            &payment.payment_id,
            &payment.reference_id,
            &payment.payment_request_id,
        ]
        .into_iter()
        .all(|s| valid_reference(s))
    {
        return StatusCode::UNPROCESSABLE_ENTITY;
    }

    let mut captures = Vec::with_capacity(payment.captures.len());
    for capture in payment.captures {
        if !valid_reference(&capture.capture_id) {
            return StatusCode::UNPROCESSABLE_ENTITY;
        }
        let Ok(stamp) = OffsetDateTime::parse(&capture.capture_timestamp, &Rfc3339)
            .map(|stamp| stamp.to_offset(UtcOffset::UTC))
        else {
            return StatusCode::UNPROCESSABLE_ENTITY;
        };
        let Ok(stamp) = stamp.format(&Rfc3339) else {
            return StatusCode::UNPROCESSABLE_ENTITY;
        };
        let data = json!({"payment_id": payment.payment_id, "reference_id": payment.reference_id,
            "payment_request_id": payment.payment_request_id, "currency": payment.currency,
            "capture_id": capture.capture_id, "capture_timestamp": stamp,
            "capture_amount": capture.capture_amount});
        captures.push((capture.capture_id, data));
    }
    // A fixed ordering keeps overlapping capture batches from locking inbox IDs in reverse order.
    captures.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    if captures.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return StatusCode::UNPROCESSABLE_ENTITY;
    }

    let result = run(&account.pool, move |tx| {
        tx.batch("SET LOCAL transaction_timeout = '10s'")?;
        for (delivery, data) in captures {
            let fingerprint = Sha256::digest(data.to_string().as_bytes());
            let row = tx.query_one(
                "SELECT event_id::text, disposition FROM system.accept_inbox($1, 'xendit', $2, $3, $4, $5)",
                &[&XENDIT_CAPTURE, &account.business, &delivery, &fingerprint.as_slice(), &data],
            )?;
            if row.get::<_, &str>(1) == "conflict" {
                // The persisted inbox ID is an opaque lookup reference.
                let reference: &str = row.get(0);
                tx.after_commit(move_conflict(reference.to_owned()));
            }
        }
        Ok(())
    }).await;
    if result.is_ok() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

fn move_conflict(reference: String) -> impl FnOnce() + Send {
    move || eprintln!("Webhook review reference={reference} category=fingerprint_conflict")
}
