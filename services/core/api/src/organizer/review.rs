//! The verification queue for Console staff (F02-03).
//!
//! Staff sign in to Console and send their bearer token. Core authenticates the session
//! for the Console app, then `kemxtri_organizer::verification_queue` checks the staff
//! grant (`organizers.verification.review` or `.assign`) in the transaction that does
//! the work. A decision queues one mail to the applicant's owner account, in the same
//! transaction. The mail carries no outcome: the applicant reads it signed in.

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_organizer::verification_queue::{self as queue, Outcome};
use kemxtri_postgres::{Audit, Tx, error::CommandError, run};
use serde::Deserialize;
use serde_json::json;

use super::{Organizer, Reply, invalid, web::failed};
use crate::{
    auth::{authenticate_app, policy::SessionApp},
    notifications::{self, Notice},
    resend::Locale,
    rpc::{Actor, UserKind},
};

/// The result mail stays valid for a week, long enough to be read after a weekend.
const RESULT_MAIL_SECONDS: i64 = 7 * 24 * 60 * 60;

fn staff(tx: &Tx<'_>, headers: &HeaderMap) -> Result<Actor, CommandError> {
    let actor = authenticate_app(tx, headers, "", Some(SessionApp::Console))?;
    if actor.kind != UserKind::Internal {
        return Err(CommandError::forbidden());
    }
    Ok(actor)
}

fn round_number(round: &str) -> Result<i32, super::Error> {
    round
        .parse::<i32>()
        .ok()
        .filter(|round| *round >= 1)
        .ok_or_else(invalid)
}

pub(super) async fn list(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let now_ms = SystemClock.now_unix_ms();
    let rounds = run(&organizer.pool, move |tx| {
        let actor = staff(tx, &headers)?;
        queue::queue(tx, &actor.user_id, now_ms)
    })
    .await
    .map_err(failed)?;
    // Online submission is accepted around the clock. Staff review in service hours, so
    // each round says whether it arrived while staff were serving.
    let calendar = &organizer.calendar;
    let in_service = |ms: i64| {
        time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
            .is_ok_and(|at| calendar.is_service_open(at))
    };
    let rounds: Vec<_> = rounds
        .iter()
        .map(|round| {
            let mut value = serde_json::to_value(round).unwrap_or_default();
            value["receivedInService"] = json!(in_service(round.submitted_at_ms));
            value
        })
        .collect();
    Ok(Json(json!({
        "asOf": now_ms,
        "serviceOpen": in_service(now_ms),
        "serviceHours": "09:00-17:00 WIB",
        "rounds": rounds
    }))
    .into_response())
}

pub(super) async fn reviewers(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let reviewers = run(&organizer.pool, move |tx| {
        let actor = staff(tx, &headers)?;
        queue::reviewers(tx, &actor.user_id)
    })
    .await
    .map_err(failed)?;
    Ok(Json(json!({ "reviewers": reviewers })).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Assign {
    reviewer: String,
}

pub(super) async fn assign(
    State(organizer): State<Organizer>,
    Path((application, round)): Path<(String, String)>,
    headers: HeaderMap,
    body: Result<Json<Assign>, axum::extract::rejection::JsonRejection>,
) -> Reply {
    let Json(assign) = body.map_err(|_| invalid())?;
    let round = round_number(&round)?;
    let now_ms = SystemClock.now_unix_ms();
    let assigned = run(&organizer.pool, move |tx| {
        let actor = staff(tx, &headers)?;
        let audit = Audit::new(actor.user_id, now_ms);
        queue::assign(tx, &audit, &application, round, &assign.reviewer)
    })
    .await
    .map_err(failed)?;
    Ok(Json(assigned).into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Decide {
    outcome: String,
    reason: String,
}

pub(super) async fn decide(
    State(organizer): State<Organizer>,
    Path((application, round)): Path<(String, String)>,
    headers: HeaderMap,
    body: Result<Json<Decide>, axum::extract::rejection::JsonRejection>,
) -> Reply {
    let Json(decision) = body.map_err(|_| invalid())?;
    let outcome = Outcome::parse(&decision.outcome).ok_or_else(invalid)?;
    let round = round_number(&round)?;
    let now_ms = SystemClock.now_unix_ms();
    let origin = organizer.site.origin.clone();
    let decided = run(&organizer.pool, move |tx| {
        let actor = staff(tx, &headers)?;
        let audit = Audit::new(actor.user_id, now_ms);
        let decided = queue::decide(tx, &audit, &application, round, outcome, &decision.reason)?;
        notify_owner(tx, &origin, &decided)?;
        Ok(decided)
    })
    .await
    .map_err(failed)?;
    let status = if decided.replayed {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    Ok((status, Json(decided.round)).into_response())
}

/// Queues the result mail for the owner account. A repeat of the same round queues
/// nothing, and an owner without a usable address is skipped: the result is still on
/// the application page.
fn notify_owner(tx: &Tx<'_>, origin: &str, decided: &queue::Decided) -> Result<(), CommandError> {
    let Some(owner) = decided.owner_account.as_deref() else {
        return Ok(());
    };
    let Some(row) = tx.query_opt(
        "SELECT u.email, u.name,
                coalesce((SELECT p.language FROM organizers.legacy_profiles p
                          WHERE p.legacy_user_id = u.id), 'id')
         FROM accounts.users u WHERE u.id = $1 AND u.verified AND NOT u.disabled",
        &[&owner],
    )?
    else {
        return Ok(());
    };
    let (email, name, language): (String, String, String) =
        (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let link = format!(
        "{}/applications/{}",
        origin.trim_end_matches('/'),
        decided.round.organizer_id
    );
    let reference = format!("{}:{}", decided.round.application_id, decided.round.round);
    notifications::enqueue_result(
        tx,
        &Notice {
            locale: Locale::from_code(&language).unwrap_or(Locale::Indonesian),
            account: owner,
            recipient: &email,
            link: &link,
            name: &name,
            reference: &reference,
            lifetime_seconds: RESULT_MAIL_SECONDS,
        },
    )?;
    Ok(())
}

/// A stored proof for the reviewer assigned to the round. It is sent as a private
/// attachment and the read is logged.
pub(super) async fn proof(
    State(organizer): State<Organizer>,
    Path((application, document)): Path<(String, String)>,
    headers: HeaderMap,
) -> Reply {
    let now_ms = SystemClock.now_unix_ms();
    let (_, media_type, bytes) = run(&organizer.pool, move |tx| {
        let actor = staff(tx, &headers)?;
        queue::proof(tx, &actor.user_id, &application, &document, now_ms)
    })
    .await
    .map_err(failed)?;
    let mut response = bytes.into_response();
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, media_type.as_str()),
        (header::CONTENT_DISPOSITION, "attachment"),
        (header::CACHE_CONTROL, "private, no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        if let Ok(value) = HeaderValue::from_str(value) {
            headers.insert(name, value);
        }
    }
    Ok(response)
}
