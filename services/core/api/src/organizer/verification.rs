//! The Personal and Organization application form (F02-02).
//!
//! The account comes from the session. The organizer in the URL only names which
//! membership Core checks, and the application a client names must be the stored one
//! for that organizer. Core resolves both and re-checks the grant in the same
//! transaction as the read or write.

use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_organizer::{
    application_form::{self, DocumentKind, Edit, Fields},
    onboarding::Kind,
};
use kemxtri_postgres::{Audit, error::CommandError, run};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    Error, Organizer, Reply,
    documents::{self, DocumentError, OrganizerKind},
    inspect, invalid,
    onboarding::account,
    web::{failed, same_origin},
};

fn unprocessable(key: &str, params: Value) -> Error {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({ "key": key, "params": params })),
    )
}

/// Like [`failed`], but a rule the form broke keeps its message so the page can say
/// which value or proof is missing.
fn refused(error: CommandError) -> Error {
    match error {
        CommandError::Validation { field, text, .. } => {
            unprocessable(&text.key, json!({ "field": field, "values": text.params }))
        }
        error => failed(error),
    }
}

fn form_json(organizer: &Organizer, form: &application_form::Form) -> Response {
    let mut body = serde_json::to_value(form).unwrap_or(Value::Null);
    body["maxAttachmentBytes"] = json!(organizer.max_document_bytes);
    Json(body).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Named {
    application_id: Option<String>,
}

pub(super) async fn read(
    State(organizer): State<Organizer>,
    Path(organizer_id): Path<String>,
    Query(named): Query<Named>,
    headers: HeaderMap,
) -> Reply {
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let form = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        application_form::read(
            tx,
            &actor.user_id,
            &organizer_id,
            named.application_id.as_deref(),
        )
    })
    .await
    .map_err(failed)?;
    Ok(form_json(&organizer, &form))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Save {
    application_id: String,
    version: i64,
    fields: Fields,
    access_granted: bool,
    profile_version: Option<i64>,
}

pub(super) async fn save(
    State(organizer): State<Organizer>,
    Path(organizer_id): Path<String>,
    headers: HeaderMap,
    body: Result<Json<Save>, axum::extract::rejection::JsonRejection>,
) -> Reply {
    same_origin(&organizer, &headers)?;
    let Json(save) = body.map_err(|_| invalid())?;
    if save.version < 0 {
        return Err(invalid());
    }
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let form = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        let audit = Audit::new(actor.user_id, SystemClock.now_unix_ms());
        application_form::save(
            tx,
            &audit,
            &organizer_id,
            &save.application_id,
            Edit {
                expected: save.version,
                fields: &save.fields,
                access_granted: save.access_granted,
                profile_version: save.profile_version,
            },
        )
    })
    .await
    .map_err(refused)?;
    Ok(form_json(&organizer, &form))
}

fn document_error(error: DocumentError) -> Error {
    match error {
        DocumentError::Forbidden => failed(CommandError::forbidden()),
        DocumentError::TooLarge => (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({"key":"error.organizer.document.tooLarge","params":{}})),
        ),
        DocumentError::InspectionUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"key":"error.organizer.document.unavailable","params":{}})),
        ),
        DocumentError::Empty => unprocessable("error.organizer.document.empty", json!({})),
        DocumentError::Unsupported | DocumentError::UnsupportedKind => {
            unprocessable("error.organizer.document.unsupported", json!({}))
        }
        DocumentError::InvalidFile => unprocessable("error.organizer.document.invalid", json!({})),
    }
}

/// Stores one proof. The body is the file itself and `Content-Type` its type.
pub(super) async fn upload(
    State(organizer): State<Organizer>,
    Path((organizer_id, kind)): Path<(String, String)>,
    Query(named): Query<Named>,
    headers: HeaderMap,
    body: Bytes,
) -> Reply {
    same_origin(&organizer, &headers)?;
    let kind = DocumentKind::parse(&kind).ok_or_else(invalid)?;
    let application_id = named.application_id.ok_or_else(invalid)?;
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(invalid)?
        .to_owned();
    let max = organizer.max_document_bytes;
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let outcome = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        let audit = Audit::new(actor.user_id, SystemClock.now_unix_ms());
        // Authorize first, so an outsider learns nothing about file rules.
        // The write lock is taken here, once, so two uploads cannot deadlock.
        let organizer_kind = match application_form::begin_upload(
            tx,
            &audit.user_id,
            &organizer_id,
            &application_id,
        )? {
            Kind::Personal => OrganizerKind::Personal,
            Kind::Organization => OrganizerKind::Organization,
        };
        let media = match documents::inspect_content(
            organizer_kind,
            match kind {
                DocumentKind::Identity => documents::DocumentKind::Identity,
                DocumentKind::Bank => documents::DocumentKind::Bank,
                DocumentKind::Tax => documents::DocumentKind::Tax,
                DocumentKind::Nib => documents::DocumentKind::Nib,
            },
            max,
            &content_type,
            &body,
            inspect::inspect,
        ) {
            Ok(media) => media,
            Err(error) => return Ok(Err(error)),
        };
        application_form::store_document(
            tx,
            &audit,
            &organizer_id,
            &application_id,
            kind,
            media.content_type(),
            &body,
        )
        .map(Ok)
    })
    .await
    .map_err(failed)?;
    let receipt = outcome.map_err(document_error)?;
    Ok((StatusCode::CREATED, Json(receipt)).into_response())
}

/// A stored proof, for the applicant only. It is sent as a private attachment.
pub(super) async fn download(
    State(organizer): State<Organizer>,
    Path((organizer_id, id)): Path<(String, String)>,
    Query(named): Query<Named>,
    headers: HeaderMap,
) -> Reply {
    let application_id = named.application_id.ok_or_else(invalid)?;
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let (media_type, bytes) = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        application_form::document(tx, &actor.user_id, &organizer_id, &application_id, &id)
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Submit {
    application_id: String,
}

pub(super) async fn submit(
    State(organizer): State<Organizer>,
    Path(organizer_id): Path<String>,
    headers: HeaderMap,
    body: Result<Json<Submit>, axum::extract::rejection::JsonRejection>,
) -> Reply {
    same_origin(&organizer, &headers)?;
    let Json(submit) = body.map_err(|_| invalid())?;
    let cookie_name = organizer.site.cookie_name("kemxtri");
    let calendar = organizer.calendar.clone();
    let now_ms = SystemClock.now_unix_ms();
    let form = run(&organizer.pool, move |tx| {
        let actor = account(tx, &headers, &cookie_name)?;
        let audit = Audit::new(actor.user_id, now_ms);
        application_form::submit(
            tx,
            &audit,
            &organizer_id,
            &submit.application_id,
            now_ms,
            |at| super::review_due_ms(&calendar, at),
        )
    })
    .await
    .map_err(refused)?;
    Ok(form_json(&organizer, &form))
}
