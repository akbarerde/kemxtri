//! Email notifications. Producers enqueue in the transaction that issues a
//! challenge. The Worker sends through the Resend adapter, and authenticated
//! Resend webhooks project the delivery status.
//!
//! Sensitive mail content (address, link, name) stays in
//! `notifications.deliveries` only while the email is queued. Outbox events,
//! logs, status responses and job rows carry the opaque delivery ID, the kind,
//! the template version, attempts and status.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{ModuleMigrations, Pool, Tx, error::CommandError, run};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tokio::sync::watch;
use uuid::Uuid;

use crate::{
    config::optional,
    durable,
    local_mail::MailKind,
    resend::{
        Delivery, DeliveryStatus, HttpTransport, Locale, PreparedEmail, PreviousAttempts,
        RetryReason, SendOutcome, TEMPLATE_VERSION, Transport,
    },
};

pub const MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "notifications",
    schema: "notifications",
    steps: &[
        (1, include_str!("notifications.sql")),
        (2, include_str!("notifications_result.sql")),
    ],
};

const EMAIL: &str = "notifications.email";
const EVENT: &str = "notifications.resend_event";
const POLL: Duration = Duration::from_millis(500);
const LEASE_SECONDS: i32 = 30;
/// A safety stop. The real limits are time: the challenge's expiry and Resend's 24-hour
/// idempotency window, both enforced by the adapter.
pub const MAX_ATTEMPTS: i64 = 120;
const MAX_RETRY_DELAY_SECONDS: u64 = 900;
const SWEEP_EVERY: u32 = 60;
const WEBHOOK_TOLERANCE_SECONDS: i64 = 300;
const WEBHOOK_BODY_LIMIT: usize = 64 * 1024;

/// One challenge email. The caller already issued `token_hash` in `accounts.links`.
pub struct Challenge<'a> {
    pub kind: MailKind,
    pub locale: Locale,
    pub recipient: &'a str,
    pub link: &'a str,
    pub name: &'a str,
    pub token_hash: &'a str,
    pub lifetime_seconds: i64,
}

/// Records the email and its outbox job. Call in the transaction that issues
/// the challenge, so a rollback also drops the email. Returns the delivery ID.
pub fn enqueue(tx: &Tx<'_>, challenge: &Challenge<'_>) -> Result<String, CommandError> {
    let id = Uuid::now_v7().to_string();
    tx.execute(
        "INSERT INTO notifications.deliveries
            (id, kind, template_version, locale, challenge_hash, recipient, link, display_name, expires_at)
         VALUES ($1::text::uuid, $2, $3, $4, $5, $6, $7, $8,
                 clock_timestamp() + make_interval(secs => $9))",
        &[
            &id,
            &challenge.kind.label(),
            &(TEMPLATE_VERSION as i16),
            &challenge.locale.code(),
            &challenge.token_hash,
            &challenge.recipient,
            &challenge.link,
            &challenge.name,
            &(challenge.lifetime_seconds as f64),
        ],
    )?;
    request(tx, &id, challenge.kind)?;
    Ok(id)
}

fn request(tx: &Tx<'_>, id: &str, kind: MailKind) -> Result<(), CommandError> {
    let data = json!({"kind": kind.label(), "templateVersion": TEMPLATE_VERSION});
    tx.query_one(
        "SELECT system.enqueue_outbox($1, 'notification.requested.v1', $2, NULL, NULL, NULL, $3)",
        &[&EMAIL, &id, &data],
    )?;
    Ok(())
}

/// A result mail for one account. `reference` names the business event, such as one
/// application round, so a repeat of the same event queues nothing. The mail carries no
/// outcome or reason: `link` opens the page where the signed-in account reads them.
pub struct Notice<'a> {
    pub locale: Locale,
    pub account: &'a str,
    pub recipient: &'a str,
    pub link: &'a str,
    pub name: &'a str,
    pub reference: &'a str,
    pub lifetime_seconds: i64,
}

/// Queues a result mail in the caller's transaction. Returns the delivery ID, or `None`
/// when `reference` was already queued.
pub fn enqueue_result(tx: &Tx<'_>, result: &Notice<'_>) -> Result<Option<String>, CommandError> {
    let id = Uuid::now_v7().to_string();
    let hash = format!("application-result:{}", result.reference);
    let inserted = tx.execute(
        "INSERT INTO notifications.deliveries
            (id, kind, template_version, locale, challenge_hash, recipient, link, display_name,
             account_id, expires_at)
         VALUES ($1::text::uuid, 'application-result', $2, $3, $4, $5, $6, $7, $8,
                 clock_timestamp() + make_interval(secs => $9))
         ON CONFLICT (challenge_hash) DO NOTHING",
        &[
            &id,
            &(TEMPLATE_VERSION as i16),
            &result.locale.code(),
            &hash,
            &result.recipient,
            &result.link,
            &result.name,
            &result.account,
            &(result.lifetime_seconds as f64),
        ],
    )?;
    if inserted == 0 {
        return Ok(None);
    }
    request(tx, &id, MailKind::ApplicationResult)?;
    Ok(Some(id))
}

// --- Worker -----------------------------------------------------------------

/// Where the Worker sends mail.
pub enum Route<T> {
    Resend {
        from: String,
        transport: Arc<Mutex<T>>,
    },
    /// Resend is not configured. Local origins may capture the link for tests.
    Local,
}

pub fn route_from_env() -> Route<HttpTransport> {
    match (optional("RESEND_API_KEY"), optional("MAIL_FROM")) {
        (Some(key), Some(from)) => Route::Resend {
            from,
            transport: Arc::new(Mutex::new(HttpTransport::new(key))),
        },
        _ => Route::Local,
    }
}

pub async fn consume(pool: Pool, mut stop: watch::Receiver<bool>) {
    let route = route_from_env();
    if matches!(route, Route::Local) {
        eprintln!(
            "Notifications: Resend is not configured. Email is only captured for local origins."
        );
    }
    // One email per tick keeps to Resend's default rate of two requests per second.
    let mut interval = tokio::time::interval(POLL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut ticks = 0u32;
    loop {
        tokio::select! {
            biased;
            _ = stop.changed() => return,
            _ = interval.tick() => {}
        }
        if send_next(&pool, &route).await.is_err() {
            eprintln!("Notification delivery claim failed");
        }
        if apply_next(&pool).await.is_err() {
            eprintln!("Notification event claim failed");
        }
        ticks = ticks.wrapping_add(1);
        if ticks.is_multiple_of(SWEEP_EVERY) && sweep_expired(&pool).await.is_err() {
            eprintln!("Notification expiry sweep failed");
        }
    }
}

/// Drops the mail content of emails whose challenge has expired while they were still queued,
/// for example when the Worker was down. Returns how many were swept.
pub async fn sweep_expired(pool: &Pool) -> Result<u64, CommandError> {
    run(pool, |tx| {
        Ok(tx.execute(
            "UPDATE notifications.deliveries
             SET state = 'expired', recipient = NULL, link = NULL, display_name = NULL
             WHERE state = 'queued' AND expires_at < clock_timestamp()",
            &[],
        )?)
    })
    .await
}

struct Job {
    id: String,
    token: String,
    attempts: i64,
}

async fn claim(pool: &Pool, consumer: &'static str) -> Result<Option<Job>, CommandError> {
    run(pool, move |tx| {
        let row = tx.query_opt(
            "SELECT id::text, lease_token::text, attempts FROM system.claim_job($1, $2)",
            &[&consumer, &LEASE_SECONDS],
        )?;
        Ok(row.map(|row| Job {
            id: row.get(0),
            token: row.get(1),
            attempts: row.get(2),
        }))
    })
    .await
}

fn settle(
    tx: &Tx<'_>,
    job: &Job,
    result: &str,
    failure: Option<&str>,
) -> Result<bool, CommandError> {
    Ok(tx
        .query_one(
            "SELECT system.settle_job($1::text::uuid, $2::text::uuid,
                                      $3::text::system.job_result, $4::text::system.job_failure)",
            &[&job.id, &job.token, &result, &failure],
        )?
        .get(0))
}

fn require(settled: bool) -> Result<(), CommandError> {
    if settled {
        Ok(())
    } else {
        Err(CommandError::database("Notification job lease ended."))
    }
}

struct Mail {
    id: String,
    kind: String,
    version: i16,
    locale: String,
    state: String,
    recipient: Option<String>,
    link: Option<String>,
    name: Option<String>,
    sender: Option<String>,
    first_attempt: Option<i64>,
    may_have_sent: bool,
    expires_at: i64,
    /// Database clock, the same one that stamped `first_attempt` and `expires_at`.
    now: i64,
    owned: bool,
}

fn load(tx: &Tx<'_>, job: &str) -> Result<Option<Mail>, CommandError> {
    // The challenge must still exist and belong to an account that Core manages.
    // This is also the owner gate: a linked identity provider sends its own mail.
    let row = tx.query_opt(
        "SELECT d.id::text, d.kind, d.template_version, d.locale, d.state, d.recipient, d.link,
                d.display_name, d.sender, floor(extract(epoch FROM d.first_attempt_at))::bigint,
                d.may_have_sent, floor(extract(epoch FROM d.expires_at))::bigint,
                floor(extract(epoch FROM clock_timestamp()))::bigint,
                CASE WHEN d.kind = 'application-result'
                     THEN EXISTS (SELECT 1 FROM accounts.users u
                                  WHERE u.id = d.account_id AND u.verified AND NOT u.disabled)
                     ELSE EXISTS (SELECT 1 FROM accounts.links l JOIN accounts.users u ON u.id = l.user_id
                                  WHERE l.token_hash = d.challenge_hash
                                    AND l.expires_at > clock_timestamp()
                                    AND NOT u.disabled AND u.oidc_issuer IS NULL) END
         FROM system.jobs j
         JOIN system.outbox_events e ON e.id = j.outbox_id
         JOIN notifications.deliveries d ON d.id = CASE WHEN e.event_type = 'notification.requested.v1'
                                                        THEN e.aggregate_id::uuid END
         WHERE j.id = $1::text::uuid",
        &[&job],
    )?;
    Ok(row.map(|row| Mail {
        id: row.get(0),
        kind: row.get(1),
        version: row.get(2),
        locale: row.get(3),
        state: row.get(4),
        recipient: row.get(5),
        link: row.get(6),
        name: row.get(7),
        sender: row.get(8),
        first_attempt: row.get(9),
        may_have_sent: row.get(10),
        expires_at: row.get(11),
        now: row.get(12),
        owned: row.get(13),
    }))
}

enum End {
    /// Another claim already handled this email.
    Settled,
    Done {
        state: &'static str,
        provider: Option<Uuid>,
    },
    Retry {
        after_seconds: Option<u64>,
        may_have_sent: bool,
    },
    Fail {
        state: &'static str,
        failure: &'static str,
    },
}

/// Sends or captures the next queued email. Returns whether a job was claimed.
pub async fn send_next<T>(pool: &Pool, route: &Route<T>) -> Result<bool, CommandError>
where
    T: Transport + Send + 'static,
{
    let Some(job) = claim(pool, EMAIL).await? else {
        return Ok(false);
    };
    let job_id = job.id.clone();
    let Some(mail) = run(pool, move |tx| load(tx, &job_id)).await? else {
        run(pool, move |tx| {
            require(settle(tx, &job, "failed", Some("rejected"))?)
        })
        .await?;
        return Ok(true);
    };
    let kind = MailKind::parse(&mail.kind);
    let end = decide(pool, route, &mail, job.attempts, kind).await;
    let label = match &end {
        End::Settled => mail.state.clone(),
        End::Done { state, .. } | End::Fail { state, .. } => (*state).to_owned(),
        End::Retry { .. } => "retry".to_owned(),
    };
    let attempts = i32::try_from(job.attempts).unwrap_or(i32::MAX);
    let id = mail.id;
    run(pool, move |tx| {
        finish(tx, &job, &id, attempts, end)?;
        // Log only what committed: a lost lease rolls the result back.
        if let Some(kind) = kind {
            let attempt = i64::from(attempts);
            tx.after_commit(move || kind.log(&id, &label, attempt));
        }
        Ok(())
    })
    .await?;
    Ok(true)
}

async fn decide<T>(
    pool: &Pool,
    route: &Route<T>,
    mail: &Mail,
    attempts: i64,
    kind: Option<MailKind>,
) -> End
where
    T: Transport + Send + 'static,
{
    let (Some(kind), Some(locale), Some(id)) = (
        kind,
        Locale::from_code(&mail.locale),
        Uuid::parse_str(&mail.id).ok(),
    ) else {
        return End::Fail {
            state: "review",
            failure: "rejected",
        };
    };
    if mail.state != "queued" {
        return End::Settled;
    }
    let (Some(recipient), Some(link)) = (mail.recipient.as_deref(), mail.link.as_deref()) else {
        return End::Fail {
            state: "review",
            failure: "rejected",
        };
    };
    if !mail.owned {
        return End::Done {
            state: "superseded",
            provider: None,
        };
    }
    match route {
        Route::Local => {
            let link = link.to_owned();
            let state = tokio::task::spawn_blocking(move || kind.capture(&link))
                .await
                .unwrap_or("local_capture_failed");
            End::Done {
                state,
                provider: None,
            }
        }
        Route::Resend { from, transport } => {
            let sender = mail.sender.clone().unwrap_or_else(|| from.clone());
            let rendered = kind
                .template(locale)
                .render(link, mail.name.as_deref().unwrap_or_default());
            // A rollout must not change a queued email: only the frozen revision may send it.
            if i16::try_from(rendered.version) != Ok(mail.version) {
                return End::Fail {
                    state: "review",
                    failure: "rejected",
                };
            }
            let prepared = PreparedEmail::new(
                id,
                &sender,
                recipient,
                rendered,
                u64::try_from(mail.expires_at).ok(),
            );
            let previous = mail
                .first_attempt
                .and_then(|first| u64::try_from(first).ok())
                .map(|first_at_seconds| PreviousAttempts {
                    first_at_seconds,
                    may_have_sent: mail.may_have_sent,
                });
            let attempt = if previous.is_some() {
                u32::try_from(attempts.max(2)).unwrap_or(u32::MAX)
            } else {
                1
            };
            // Persist the in-flight mark first: a crash after the request may still have sent it.
            let (mark_id, mark_sender) = (mail.id.clone(), sender);
            let marked = run(pool, move |tx| {
                Ok(tx.execute(
                    "UPDATE notifications.deliveries
                     SET sender = COALESCE(sender, $2), may_have_sent = TRUE,
                         first_attempt_at = COALESCE(first_attempt_at, clock_timestamp())
                     WHERE id = $1::text::uuid AND state = 'queued'",
                    &[&mark_id, &mark_sender],
                )?)
            })
            .await;
            if !matches!(marked, Ok(1)) {
                // Nothing was sent: only the database failed. Keep the safety stop.
                return retry_or_review(
                    RetryReason::RateLimited,
                    None,
                    attempts,
                    mail.may_have_sent,
                );
            }
            let transport = Arc::clone(transport);
            let now = u64::try_from(mail.now).unwrap_or_default();
            let report = tokio::task::spawn_blocking(move || {
                let mut transport = transport.lock().unwrap_or_else(PoisonError::into_inner);
                prepared.send(&mut *transport, now, attempt, previous)
            })
            .await;
            let Ok(report) = report else {
                return End::Retry {
                    after_seconds: None,
                    may_have_sent: true,
                };
            };
            outcome(report.outcome, attempts, mail.may_have_sent)
        }
    }
}

fn outcome(result: SendOutcome, attempts: i64, may_have_sent: bool) -> End {
    match result {
        SendOutcome::Accepted(provider) => End::Done {
            state: "accepted",
            provider: Some(provider),
        },
        SendOutcome::Retry {
            reason,
            after_seconds,
        } => retry_or_review(reason, after_seconds, attempts, may_have_sent),
        SendOutcome::PayloadConflict | SendOutcome::Reconcile => End::Fail {
            state: "review",
            failure: "provider_outcome_unknown",
        },
        SendOutcome::QuotaExceeded => End::Fail {
            state: "review",
            failure: "rejected",
        },
        SendOutcome::Rejected(_) => End::Fail {
            state: "rejected",
            failure: "rejected",
        },
        SendOutcome::Expired => End::Fail {
            state: "expired",
            failure: "rejected",
        },
    }
}

/// 10 s, 20 s, 40 s … up to 15 minutes.
fn retry_delay(attempts: i64) -> u64 {
    let exponent = u32::try_from(attempts.saturating_sub(1).clamp(0, 7)).unwrap_or(7);
    10u64.saturating_mul(1 << exponent)
}

fn retry_or_review(
    reason: RetryReason,
    after_seconds: Option<u64>,
    attempts: i64,
    may_have_sent: bool,
) -> End {
    let may_have_sent = may_have_sent || reason.may_have_sent();
    if attempts >= MAX_ATTEMPTS {
        End::Fail {
            state: "review",
            failure: if may_have_sent {
                "provider_outcome_unknown"
            } else {
                "transient"
            },
        }
    } else {
        End::Retry {
            after_seconds,
            may_have_sent,
        }
    }
}

fn finish(tx: &Tx<'_>, job: &Job, id: &str, attempts: i32, end: End) -> Result<(), CommandError> {
    const CLEAR: &str = "recipient = NULL, link = NULL, display_name = NULL";
    match end {
        End::Settled => require(settle(tx, job, "succeeded", None)?),
        End::Done { state, provider } => {
            require(settle(tx, job, "succeeded", None)?)?;
            let provider = provider.map(|provider| provider.to_string());
            write(
                tx,
                &format!(
                    "UPDATE notifications.deliveries SET state = $2, provider_id = $3::text::uuid,
                         attempts = $4, {CLEAR} WHERE id = $1::text::uuid AND state = 'queued'"
                ),
                &[&id, &state, &provider, &attempts],
            )
        }
        End::Fail { state, failure } => {
            require(settle(tx, job, "failed", Some(failure))?)?;
            write(
                tx,
                &format!(
                    "UPDATE notifications.deliveries SET state = $2, attempts = $3, {CLEAR}
                     WHERE id = $1::text::uuid AND state = 'queued'"
                ),
                &[&id, &state, &attempts],
            )
        }
        End::Retry {
            after_seconds,
            may_have_sent,
        } => {
            require(settle(tx, job, "retry", Some("transient"))?)?;
            // Back off for minutes, not seconds, so an outage of the provider does not
            // use up the attempts. Retry-After can only lengthen the wait.
            let seconds = after_seconds
                .unwrap_or_default()
                .max(retry_delay(job.attempts))
                .min(MAX_RETRY_DELAY_SECONDS) as f64;
            tx.execute(
                "UPDATE system.jobs
                 SET available_at = GREATEST(available_at, clock_timestamp() + make_interval(secs => $2))
                 WHERE id = $1::text::uuid",
                &[&job.id, &seconds],
            )?;
            write(
                tx,
                "UPDATE notifications.deliveries SET attempts = $2, may_have_sent = $3
                 WHERE id = $1::text::uuid AND state = 'queued'",
                &[&id, &attempts, &may_have_sent],
            )
        }
    }
}

fn write(
    tx: &Tx<'_>,
    sql: &str,
    params: &[&(dyn postgres::types::ToSql + Sync)],
) -> Result<(), CommandError> {
    if tx.execute(sql, params)? == 1 {
        Ok(())
    } else {
        Err(CommandError::database(
            "Notification changed during delivery.",
        ))
    }
}

// --- Provider status --------------------------------------------------------

/// Applies the next authenticated Resend event to its delivery.
pub async fn apply_next(pool: &Pool) -> Result<bool, CommandError> {
    let Some(job) = claim(pool, EVENT).await? else {
        return Ok(false);
    };
    let reference = job.id.clone();
    let applied = run(pool, move |tx| apply(tx, &job)).await;
    if applied.is_err() {
        eprintln!("Notification event job reference={reference} action=retry");
    }
    Ok(true)
}

fn apply(tx: &Tx<'_>, job: &Job) -> Result<(), CommandError> {
    let event = tx.query_opt(
        "SELECT i.data FROM system.jobs j JOIN system.inbox_events i ON i.id = j.inbox_id
         WHERE j.id = $1::text::uuid AND i.source = 'resend'",
        &[&job.id],
    )?;
    let data: Option<Value> = event.map(|row| row.get(0));
    let parsed = data.as_ref().and_then(|data| {
        let kind = data.get("type")?.as_str()?;
        let provider = Uuid::parse_str(data.get("email_id")?.as_str()?).ok()?;
        Some((kind, provider, data.get("occurred_at_ms")?.as_i64()?))
    });
    let Some((kind, provider, occurred_at_ms)) = parsed else {
        return require(settle(tx, job, "failed", Some("rejected"))?);
    };
    let provider_text = provider.to_string();
    let target = tx.query_opt(
        "SELECT state, last_event_ms FROM notifications.deliveries
         WHERE provider_id = $1::text::uuid FOR UPDATE",
        &[&provider_text],
    )?;
    let Some(target) = target else {
        // The event may arrive before the send result is stored.
        let (result, failure) = if job.attempts >= MAX_ATTEMPTS {
            ("failed", "rejected")
        } else {
            ("retry", "transient")
        };
        return require(settle(tx, job, result, Some(failure))?);
    };
    let state: String = target.get(0);
    let Some(status) = DeliveryStatus::parse(&state) else {
        return require(settle(tx, job, "failed", Some("rejected"))?);
    };
    let last_event_ms: Option<i64> = target.get(1);
    let mut delivery = Delivery {
        provider_id: provider,
        status,
        last_event_ms,
    };
    delivery.apply_verified(provider, kind, occurred_at_ms);
    if delivery.status != status || delivery.last_event_ms != last_event_ms {
        tx.execute(
            "UPDATE notifications.deliveries SET state = $2, last_event_ms = $3
             WHERE provider_id = $1::text::uuid",
            &[
                &provider_text,
                &delivery.status.as_str(),
                &delivery.last_event_ms,
            ],
        )?;
    }
    require(settle(tx, job, "succeeded", None)?)
}

// --- HTTP: Resend webhook and operator lookup -----------------------------------

#[derive(Clone)]
struct Webhook {
    pool: Pool,
    secret: Arc<Vec<u8>>,
}

/// `POST /api/v1/webhooks/resend`. Answers 404 until `RESEND_WEBHOOK_SECRET` is set.
pub fn webhook_router(pool: Pool) -> Result<Router, String> {
    webhook_router_with(pool, optional("RESEND_WEBHOOK_SECRET").as_deref())
}

pub fn webhook_router_with(pool: Pool, secret: Option<&str>) -> Result<Router, String> {
    let state = secret
        .map(|secret| {
            decode_secret(secret)
                .map(|secret| Webhook {
                    pool,
                    secret: Arc::new(secret),
                })
                .ok_or("RESEND_WEBHOOK_SECRET must be a Resend signing secret (whsec_…)")
        })
        .transpose()?;
    Ok(Router::new()
        .route("/api/v1/webhooks/resend", post(resend_event))
        .layer(DefaultBodyLimit::max(WEBHOOK_BODY_LIMIT))
        .with_state(state))
}

/// `GET /api/v1/operations/notifications` (list) and `/{id}` for Owners.
pub fn operations(pool: Pool) -> Router {
    Router::new()
        .route("/api/v1/operations/notifications", get(list))
        .route("/api/v1/operations/notifications/{id}", get(status))
        .with_state(pool)
}

fn decode_secret(secret: &str) -> Option<Vec<u8>> {
    let key = STANDARD
        .decode(secret.trim().strip_prefix("whsec_")?)
        .ok()?;
    (!key.is_empty()).then_some(key)
}

fn sign(key: &[u8], id: &str, timestamp: &str, body: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(id.as_bytes());
    mac.update(b".");
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);
    mac.finalize().into_bytes().to_vec()
}

/// Verifies the Svix signature headers Resend sends: HMAC-SHA256 of
/// `id.timestamp.body` and a timestamp inside the tolerance window.
fn verify(key: &[u8], headers: &HeaderMap, body: &[u8], now_seconds: i64) -> Option<String> {
    let id = headers.get("svix-id")?.to_str().ok()?;
    let timestamp = headers.get("svix-timestamp")?.to_str().ok()?;
    let signatures = headers.get("svix-signature")?.to_str().ok()?;
    let sent: i64 = timestamp.parse().ok()?;
    if (now_seconds - sent).abs() > WEBHOOK_TOLERANCE_SECONDS
        || id.is_empty()
        || id.len() > 255
        || id.chars().any(char::is_control)
    {
        return None;
    }
    let expected = sign(key, id, timestamp, body);
    signatures
        .split(' ')
        .filter_map(|candidate| candidate.strip_prefix("v1,"))
        .filter_map(|candidate| STANDARD.decode(candidate).ok())
        .any(|candidate| bool::from(candidate.ct_eq(&expected)))
        .then(|| id.to_owned())
}

async fn resend_event(
    State(webhook): State<Option<Webhook>>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let Some(webhook) = webhook else {
        return StatusCode::NOT_FOUND;
    };
    let now = SystemClock.now_unix_ms() / 1000;
    let Some(delivery_id) = verify(&webhook.secret, &headers, &body, now) else {
        return StatusCode::UNAUTHORIZED;
    };
    let Ok(message) = serde_json::from_slice::<Value>(&body) else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    let Some(kind) = message.get("type").and_then(Value::as_str) else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    if !matches!(
        kind,
        "email.sent"
            | "email.delivery_delayed"
            | "email.delivered"
            | "email.bounced"
            | "email.failed"
            | "email.suppressed"
            | "email.complained"
    ) {
        // Other events carry no delivery status for this flow.
        return StatusCode::NO_CONTENT;
    }
    let provider = message
        .pointer("/data/email_id")
        .and_then(Value::as_str)
        .and_then(|id| Uuid::parse_str(id).ok());
    let occurred = message
        .get("created_at")
        .and_then(Value::as_str)
        .and_then(|stamp| OffsetDateTime::parse(stamp, &Rfc3339).ok())
        .and_then(|stamp| i64::try_from(stamp.unix_timestamp_nanos() / 1_000_000).ok());
    let (Some(provider), Some(occurred)) = (provider, occurred) else {
        return StatusCode::UNPROCESSABLE_ENTITY;
    };
    // Keep only the fields the projection needs.
    let data = json!({"type": kind, "email_id": provider.to_string(), "occurred_at_ms": occurred});
    let fingerprint = Sha256::digest(data.to_string().as_bytes());
    let stored = run(&webhook.pool, move |tx| {
        tx.batch("SET LOCAL transaction_timeout = '10s'")?;
        let row = tx.query_one(
            "SELECT event_id::text, disposition FROM system.accept_inbox($1, 'resend', 'resend', $2, $3, $4)",
            &[&EVENT, &delivery_id, &fingerprint.as_slice(), &data],
        )?;
        if row.get::<_, &str>(1) == "conflict" {
            let reference: &str = row.get(0);
            let reference = reference.to_owned();
            tx.after_commit(move || {
                eprintln!("Webhook review reference={reference} category=fingerprint_conflict");
            });
        }
        Ok(())
    })
    .await;
    if stored.is_ok() {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    }
}

#[derive(Deserialize)]
struct ListQuery {
    kind: Option<String>,
    state: Option<String>,
    limit: Option<i64>,
}

/// Newest first, without addresses or links, so an Owner can find a delivery to look into.
async fn list(
    State(pool): State<Pool>,
    Query(query): Query<ListQuery>,
    headers: HeaderMap,
) -> Response {
    let found = run(&pool, move |tx| {
        durable::owner(tx, &headers)?;
        let limit = query.limit.unwrap_or(50).clamp(1, 100);
        let rows = tx.query(
            "SELECT id::text, kind, template_version, state, attempts,
                    floor(extract(epoch FROM created_at) * 1000)::bigint
             FROM notifications.deliveries
             WHERE ($1::text IS NULL OR kind = $1) AND ($2::text IS NULL OR state = $2)
             ORDER BY created_at DESC, id DESC LIMIT $3",
            &[&query.kind, &query.state, &limit],
        )?;
        Ok(rows
            .iter()
            .map(|row| {
                json!({"reference": row.get::<_, String>(0), "kind": row.get::<_, String>(1),
                    "templateVersion": row.get::<_, i16>(2), "state": row.get::<_, String>(3),
                    "attempts": row.get::<_, i32>(4), "createdAtMs": row.get::<_, i64>(5)})
            })
            .collect::<Vec<_>>())
    })
    .await;
    match found {
        Ok(data) => Json(data).into_response(),
        Err(error) => durable::operation_error(error),
    }
}

async fn status(State(pool): State<Pool>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    let Ok(id) = Uuid::parse_str(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let reference = id.to_string();
    let found = run(&pool, move |tx| {
        durable::owner(tx, &headers)?;
        let row = tx.query_opt(
            "SELECT kind, template_version, state, attempts, provider_id::text, last_event_ms
             FROM notifications.deliveries WHERE id = $1::text::uuid",
            &[&reference],
        )?;
        Ok(row.map(|row| {
            let mut result = json!({"reference": reference, "kind": row.get::<_, String>(0),
                "templateVersion": row.get::<_, i16>(1), "state": row.get::<_, String>(2),
                "attempts": row.get::<_, i32>(3)});
            if let Some(provider) = row.get::<_, Option<String>>(4) {
                result["providerId"] = json!(provider);
            }
            if let Some(at) = row.get::<_, Option<i64>>(5) {
                result["lastEventMs"] = json!(at);
            }
            result
        }))
    })
    .await;
    match found {
        Ok(Some(data)) => Json(data).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => durable::operation_error(error),
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    const SECRET: &str = "whsec_c3ludGhldGljLXNpZ25pbmctc2VjcmV0LWZvci10ZXN0cw==";

    fn signed(id: &str, timestamp: i64, body: &[u8]) -> HeaderMap {
        let key = decode_secret(SECRET).unwrap();
        let signature = STANDARD.encode(sign(&key, id, &timestamp.to_string(), body));
        let mut headers = HeaderMap::new();
        headers.insert("svix-id", HeaderValue::from_str(id).unwrap());
        headers.insert(
            "svix-timestamp",
            HeaderValue::from_str(&timestamp.to_string()).unwrap(),
        );
        headers.insert(
            "svix-signature",
            HeaderValue::from_str(&format!("v1,AAAA v1,{signature}")).unwrap(),
        );
        headers
    }

    #[test]
    fn secret_needs_the_signing_prefix_and_base64() {
        assert!(decode_secret(SECRET).is_some());
        assert!(decode_secret("c3ludGhldGlj").is_none());
        assert!(decode_secret("whsec_***").is_none());
        assert!(decode_secret("whsec_").is_none());
    }

    #[test]
    fn signature_binds_id_timestamp_and_body() {
        let key = decode_secret(SECRET).unwrap();
        let body = br#"{"type":"email.delivered"}"#;
        let headers = signed("msg_synthetic", 1_000_000, body);
        assert_eq!(
            verify(&key, &headers, body, 1_000_100).as_deref(),
            Some("msg_synthetic")
        );
        assert!(verify(&key, &headers, b"{}", 1_000_100).is_none());
        let mut other = headers.clone();
        other.insert("svix-id", HeaderValue::from_static("msg_other"));
        assert!(verify(&key, &other, body, 1_000_100).is_none());
        assert!(verify(&key, &HeaderMap::new(), body, 1_000_100).is_none());
    }

    #[test]
    fn stale_or_future_timestamps_are_rejected() {
        let key = decode_secret(SECRET).unwrap();
        let headers = signed("msg_synthetic", 1_000_000, b"{}");
        assert!(verify(&key, &headers, b"{}", 1_000_000 + WEBHOOK_TOLERANCE_SECONDS).is_some());
        assert!(
            verify(
                &key,
                &headers,
                b"{}",
                1_000_000 + WEBHOOK_TOLERANCE_SECONDS + 1
            )
            .is_none()
        );
        assert!(
            verify(
                &key,
                &headers,
                b"{}",
                1_000_000 - WEBHOOK_TOLERANCE_SECONDS - 1
            )
            .is_none()
        );
    }

    #[test]
    fn exhausted_retries_need_review_and_keep_the_unknown_outcome() {
        assert!(matches!(
            retry_or_review(RetryReason::Transport, None, MAX_ATTEMPTS - 1, false),
            End::Retry {
                may_have_sent: true,
                ..
            }
        ));
        assert!(matches!(
            retry_or_review(RetryReason::Transport, None, MAX_ATTEMPTS, false),
            End::Fail {
                state: "review",
                failure: "provider_outcome_unknown"
            }
        ));
        assert!(matches!(
            retry_or_review(RetryReason::RateLimited, Some(2), MAX_ATTEMPTS, false),
            End::Fail {
                state: "review",
                failure: "transient"
            }
        ));
    }
}
