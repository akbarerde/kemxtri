//! Organizer contexts and draft applications for the signed-in account.
//!
//! The account comes from the session. The organizer a client selects only chooses
//! which membership Core checks, and Core re-checks it in the same transaction.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_organizer::onboarding::{self, Kind};
use kemxtri_postgres::{Audit, error::CommandError, run};
use serde::Deserialize;
use serde_json::json;

use super::{
    Organizer, Reply, invalid,
    web::{failed, same_origin},
};
use crate::{
    auth::authenticate,
    rpc::{Actor, UserKind},
};

/// Any signed-in account except platform staff: a buyer can open and switch
/// organizers without a separate account.
pub(super) fn account(
    tx: &kemxtri_postgres::Tx<'_>,
    headers: &HeaderMap,
    cookie_name: &str,
) -> Result<Actor, CommandError> {
    let actor = authenticate(tx, headers, cookie_name)?;
    if actor.kind == UserKind::Internal {
        return Err(CommandError::forbidden());
    }
    Ok(actor)
}

pub(super) async fn list(State(organizer): State<Organizer>, headers: HeaderMap) -> Reply {
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let contexts = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        onboarding::contexts(tx, &actor.user_id)
    })
    .await
    .map_err(failed)?;
    let organizers: Vec<_> = contexts
        .into_iter()
        .map(|context| {
            json!({
                "organizerId": context.organizer_id,
                "kind": context.kind,
                "role": context.role,
                "applicationId": context.application_id,
                "status": context.status,
                "permissions": context.permissions,
            })
        })
        .collect();
    Ok(Json(json!({ "organizers": organizers })).into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Start {
    kind: String,
}

pub(super) async fn start(
    State(organizer): State<Organizer>,
    headers: HeaderMap,
    body: Result<Json<Start>, axum::extract::rejection::JsonRejection>,
) -> Reply {
    same_origin(&organizer, &headers)?;
    let Json(Start { kind }) = body.map_err(|_| invalid())?;
    let kind = Kind::parse(&kind).ok_or_else(invalid)?;
    let key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(invalid)?
        .to_owned();
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let draft = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        let audit = Audit::new(actor.user_id, SystemClock.now_unix_ms());
        onboarding::start_draft(tx, &audit, &key, kind)
    })
    .await
    .map_err(failed)?;
    let status = if draft.replayed {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    let response: Response = (
        status,
        Json(json!({
            "organizerId": draft.organizer_id,
            "applicationId": draft.application_id,
            "kind": draft.kind.as_str(),
            "status": draft.status,
        })),
    )
        .into_response();
    Ok(response)
}
