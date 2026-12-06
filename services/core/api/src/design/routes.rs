//! HTTP routes for design revisions: Organizer signs in with its session
//! cookie, Studio with its bearer token. Both resolve the design's organizer
//! and activity from storage and answer a missing design and a foreign one with
//! the same `forbidden`.

// Handlers answer a refusal with a ready axum `Response` as the `Err` side so
// `?` can leave a flow early; boxing it would only add noise to every call.
#![allow(clippy::result_large_err)]

use std::sync::Arc;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State, rejection::BytesRejection, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_merge::design::DesignError;
use kemxtri_postgres::{Pool, Tx, error::CommandError, run};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::store::{self, Caller, Failure, RevisionInput, Role, SeenProof};
use crate::{
    auth::{self, policy::SessionApp},
    config::{Config, Site},
    rpc::{Access, Actor, UserKind},
};

/// Artwork over this size is refused before it is read in full.
const MAX_UPLOAD_BYTES: usize = 5 * 1024 * 1024;

#[derive(Clone)]
struct Designs {
    pool: Pool,
    site: Arc<Site>,
}

pub fn router(pool: Pool, config: &Config) -> Router {
    let state = Designs {
        pool,
        site: Arc::new(config.sites.organizer.clone()),
    };
    Router::new()
        .route("/api/organizer/designs", post(create_design))
        .route(
            "/api/organizer/designs/{design}/artwork",
            put(upload_artwork_organizer),
        )
        .route(
            "/api/organizer/designs/{design}/revisions",
            get(list_organizer).post(create_revision_organizer),
        )
        .route(
            "/api/organizer/designs/{design}/revisions/{revision}/preview.png",
            get(preview_organizer),
        )
        .route(
            "/api/organizer/designs/{design}/revisions/{revision}/approval",
            post(approve),
        )
        .route(
            "/api/v1/studio/designs/{design}/artwork",
            put(upload_artwork_studio),
        )
        .route(
            "/api/v1/studio/designs/{design}/revisions",
            get(list_studio).post(create_revision_studio),
        )
        .route(
            "/api/v1/studio/designs/{design}/revisions/{revision}/preview.png",
            get(preview_studio),
        )
        .route(
            "/api/v1/studio/designs/{design}/revisions/{revision}/review-sample.pdf",
            get(review_sample),
        )
        .route(
            "/api/v1/studio/designs/{design}/revisions/{revision}/review",
            post(review),
        )
        .route(
            "/api/v1/studio/designs/{design}/revisions/{revision}/sample.pdf",
            get(open_sample),
        )
        .route("/api/v1/studio/designs/{design}/ready", get(ready))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
        .with_state(state)
}

fn problem(status: StatusCode, code: &str) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(json!({ "code": code })),
    )
        .into_response()
}

fn command_problem(error: &CommandError) -> Response {
    match error {
        CommandError::Validation { .. } => problem(StatusCode::UNPROCESSABLE_ENTITY, "invalid"),
        CommandError::NotFound { .. } => problem(StatusCode::NOT_FOUND, "notFound"),
        CommandError::Conflict { .. } => problem(StatusCode::CONFLICT, "conflict"),
        CommandError::Unauthorized { .. } => problem(StatusCode::UNAUTHORIZED, "signedOut"),
        CommandError::Forbidden { .. } => problem(StatusCode::FORBIDDEN, "forbidden"),
        CommandError::Database { .. } | CommandError::Render { .. } => {
            problem(StatusCode::INTERNAL_SERVER_ERROR, "unavailable")
        }
    }
}

fn design_problem(error: &DesignError) -> Response {
    let (status, code) = match error {
        DesignError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
        DesignError::Revision => (StatusCode::CONFLICT, "stale"),
        DesignError::Template => (StatusCode::UNPROCESSABLE_ENTITY, "template"),
        DesignError::Features => (StatusCode::UNPROCESSABLE_ENTITY, "features"),
        DesignError::Prefix => (StatusCode::UNPROCESSABLE_ENTITY, "prefix"),
        DesignError::Capacity => (StatusCode::UNPROCESSABLE_ENTITY, "capacity"),
        DesignError::NumberZone => (StatusCode::UNPROCESSABLE_ENTITY, "numberZone"),
        DesignError::QrZone => (StatusCode::UNPROCESSABLE_ENTITY, "qrZone"),
        DesignError::Artwork => (StatusCode::UNPROCESSABLE_ENTITY, "artwork"),
        DesignError::ApprovalRequired => (StatusCode::CONFLICT, "approvalRequired"),
        DesignError::ReviewRequired => (StatusCode::CONFLICT, "reviewRequired"),
        DesignError::PrintColorProfile | DesignError::Render(_) | DesignError::Serialize(_) => {
            eprintln!("Design proof failed: {error}");
            (StatusCode::INTERNAL_SERVER_ERROR, "unavailable")
        }
    };
    problem(status, code)
}

fn failure_problem(failure: &Failure) -> Response {
    match failure {
        Failure::Command(error) => command_problem(error),
        Failure::Design(error) => design_problem(error),
        Failure::Stale => problem(StatusCode::CONFLICT, "stale"),
    }
}

fn same_origin(site: &Site, headers: &HeaderMap) -> Result<(), Response> {
    if headers
        .get(header::ORIGIN)
        .is_some_and(|origin| origin.as_bytes() == site.origin.as_bytes())
    {
        Ok(())
    } else {
        Err(problem(StatusCode::FORBIDDEN, "origin"))
    }
}

fn authenticate(
    tx: &Tx<'_>,
    headers: &HeaderMap,
    site: &Site,
    role: Role,
) -> Result<Actor, CommandError> {
    match role {
        Role::Organizer => {
            let actor = auth::authenticate(tx, headers, &site.cookie_name("kemxtri"))?;
            if matches!(actor.kind, UserKind::Organizer | UserKind::OrganizerStaff) {
                Ok(actor)
            } else {
                Err(CommandError::forbidden())
            }
        }
        Role::Studio => {
            let actor = auth::authenticate_app(tx, headers, "", Some(SessionApp::Studio))?;
            Access::Internal.authorize(Some(&actor))?;
            Ok(actor)
        }
    }
}

/// Authenticates, runs the use case in one transaction and returns its value.
/// A failed use case only read, so it never leaves a partial write.
async fn execute<T: Send + 'static>(
    state: &Designs,
    headers: HeaderMap,
    role: Role,
    job: impl FnOnce(&Tx<'_>, &Caller<'_>, i64) -> Result<T, Failure> + Send + 'static,
) -> Result<T, Response> {
    let site = state.site.clone();
    let outcome = run(&state.pool, move |tx| {
        let actor = authenticate(tx, &headers, &site, role)?;
        let caller = Caller {
            actor: &actor,
            role,
        };
        match job(tx, &caller, SystemClock.now_unix_ms()) {
            Ok(value) => Ok(Ok(value)),
            Err(Failure::Command(error)) => Err(error),
            Err(failure) => Ok(Err(failure)),
        }
    })
    .await;
    match outcome {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(failure)) => Err(failure_problem(&failure)),
        Err(error) => Err(command_problem(&error)),
    }
}

fn id(value: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(value).map_err(|_| problem(StatusCode::FORBIDDEN, "forbidden"))
}

fn json_body<T>(input: Result<Json<T>, JsonRejection>) -> Result<T, Response> {
    input
        .map(|Json(value)| value)
        .map_err(|_| problem(StatusCode::UNPROCESSABLE_ENTITY, "invalid"))
}

fn private_file(content_type: &'static str, disposition: &'static str, bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "private, no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NewDesign {
    organizer_id: String,
    activity_id: String,
    variant_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DesignReceipt {
    id: String,
    variant_id: String,
}

async fn create_design(
    State(state): State<Designs>,
    headers: HeaderMap,
    input: Result<Json<NewDesign>, JsonRejection>,
) -> Response {
    let flow = async {
        same_origin(&state.site, &headers)?;
        let input = json_body(input)?;
        let design = execute(&state, headers, Role::Organizer, move |tx, caller, now| {
            store::create_design(
                tx,
                caller.actor,
                &input.organizer_id,
                &input.activity_id,
                &input.variant_id,
                now,
            )
        })
        .await?;
        Ok::<_, Response>((
            StatusCode::CREATED,
            Json(DesignReceipt {
                id: design.id.to_string(),
                variant_id: design.variant_id,
            }),
        ))
    };
    flow.await
        .map_or_else(|response| response, IntoResponse::into_response)
}

async fn upload(
    state: Designs,
    headers: HeaderMap,
    role: Role,
    design: String,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let flow = async {
        if role == Role::Organizer {
            same_origin(&state.site, &headers)?;
        }
        let design = id(&design)?;
        let bytes = body.map_err(|_| problem(StatusCode::PAYLOAD_TOO_LARGE, "artwork"))?;
        let receipt = execute(&state, headers, role, move |tx, caller, now| {
            store::store_artwork(tx, caller, design, &bytes, now)
        })
        .await?;
        Ok::<_, Response>((StatusCode::CREATED, Json(receipt)))
    };
    flow.await
        .map_or_else(|response| response, IntoResponse::into_response)
}

async fn upload_artwork_organizer(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    upload(state, headers, Role::Organizer, design, body).await
}

async fn upload_artwork_studio(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    upload(state, headers, Role::Studio, design, body).await
}

async fn create_revision(
    state: Designs,
    headers: HeaderMap,
    role: Role,
    design: String,
    input: Result<Json<RevisionInput>, JsonRejection>,
) -> Response {
    let flow = async {
        if role == Role::Organizer {
            same_origin(&state.site, &headers)?;
        }
        let design = id(&design)?;
        let input = json_body(input)?;
        let revision = execute(&state, headers, role, move |tx, caller, now| {
            store::create_revision(tx, caller, design, input, now)
        })
        .await?;
        Ok::<_, Response>((StatusCode::CREATED, Json(revision)))
    };
    flow.await
        .map_or_else(|response| response, IntoResponse::into_response)
}

async fn create_revision_organizer(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
    input: Result<Json<RevisionInput>, JsonRejection>,
) -> Response {
    create_revision(state, headers, Role::Organizer, design, input).await
}

async fn create_revision_studio(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
    input: Result<Json<RevisionInput>, JsonRejection>,
) -> Response {
    create_revision(state, headers, Role::Studio, design, input).await
}

async fn list(state: Designs, headers: HeaderMap, role: Role, design: String) -> Response {
    let flow = async {
        let design = id(&design)?;
        let revisions = execute(&state, headers, role, move |tx, caller, _| {
            store::list_revisions(tx, caller, design)
        })
        .await?;
        Ok::<_, Response>(Json(revisions))
    };
    flow.await
        .map_or_else(|response| response, IntoResponse::into_response)
}

async fn list_organizer(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
) -> Response {
    list(state, headers, Role::Organizer, design).await
}

async fn list_studio(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
) -> Response {
    list(state, headers, Role::Studio, design).await
}

async fn preview(
    state: Designs,
    headers: HeaderMap,
    role: Role,
    design: String,
    revision: String,
) -> Response {
    let flow = async {
        let (design, revision) = (id(&design)?, id(&revision)?);
        let png = execute(&state, headers, role, move |tx, caller, _| {
            store::preview_png(tx, caller, design, revision)
        })
        .await?;
        Ok::<_, Response>(private_file("image/png", "inline", png))
    };
    flow.await.unwrap_or_else(|response| response)
}

async fn preview_organizer(
    State(state): State<Designs>,
    Path((design, revision)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    preview(state, headers, Role::Organizer, design, revision).await
}

async fn preview_studio(
    State(state): State<Designs>,
    Path((design, revision)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    preview(state, headers, Role::Studio, design, revision).await
}

async fn approve(
    State(state): State<Designs>,
    Path((design, revision)): Path<(String, String)>,
    headers: HeaderMap,
    input: Result<Json<SeenProof>, JsonRejection>,
) -> Response {
    let flow = async {
        same_origin(&state.site, &headers)?;
        let (design, revision) = (id(&design)?, id(&revision)?);
        let seen = json_body(input)?;
        let summary = execute(&state, headers, Role::Organizer, move |tx, caller, now| {
            store::approve(tx, caller, design, revision, &seen, now)
        })
        .await?;
        Ok::<_, Response>(Json(summary))
    };
    flow.await
        .map_or_else(|response| response, IntoResponse::into_response)
}

async fn review(
    State(state): State<Designs>,
    Path((design, revision)): Path<(String, String)>,
    headers: HeaderMap,
    input: Result<Json<SeenProof>, JsonRejection>,
) -> Response {
    let flow = async {
        let (design, revision) = (id(&design)?, id(&revision)?);
        let seen = json_body(input)?;
        let summary = execute(&state, headers, Role::Studio, move |tx, caller, now| {
            store::technical_review(tx, caller, design, revision, &seen, now)
        })
        .await?;
        Ok::<_, Response>(Json(summary))
    };
    flow.await
        .map_or_else(|response| response, IntoResponse::into_response)
}

async fn review_sample(
    State(state): State<Designs>,
    Path((design, revision)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let flow = async {
        let (design, revision) = (id(&design)?, id(&revision)?);
        let pdf = execute(&state, headers, Role::Studio, move |tx, caller, _| {
            store::review_sample_pdf(tx, caller, design, revision)
        })
        .await?;
        Ok::<_, Response>(private_file(
            "application/pdf",
            "attachment; filename=\"sample.pdf\"",
            pdf,
        ))
    };
    flow.await.unwrap_or_else(|response| response)
}

async fn open_sample(
    State(state): State<Designs>,
    Path((design, revision)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let flow = async {
        let (design, revision) = (id(&design)?, id(&revision)?);
        let pdf = execute(&state, headers, Role::Studio, move |tx, caller, _| {
            store::open_in_studio(tx, caller, design, revision)
        })
        .await?;
        Ok::<_, Response>(private_file(
            "application/pdf",
            "attachment; filename=\"sample.pdf\"",
            pdf,
        ))
    };
    flow.await.unwrap_or_else(|response| response)
}

async fn ready(
    State(state): State<Designs>,
    Path(design): Path<String>,
    headers: HeaderMap,
) -> Response {
    let flow = async {
        let design = id(&design)?;
        let revision = execute(&state, headers, Role::Studio, move |tx, caller, _| {
            store::latest_ready_for_studio(tx, caller, design)
        })
        .await?;
        Ok::<_, Response>(match revision {
            Some(revision) => Json(revision).into_response(),
            None => problem(StatusCode::NOT_FOUND, "none"),
        })
    };
    flow.await.unwrap_or_else(|response| response)
}
