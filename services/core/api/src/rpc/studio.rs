//! The studio directory as the ERP screens read it: the projects and
//! wristbands Sales links to.

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_studio_directory::{ProjectRow, StudioDirectory};
use serde::{Deserialize, Serialize};

use super::{
    Actor, CodesCountsArgs, CodesRegisterArgs, CodesReserveRangeArgs, CodesRetireArgs,
    CodesSearchArgs, ListStudioProjectsArgs, ListStudioWristbandsArgs, ProductionEventArgs,
    ProductionReturnArgs, ProductionTakeArgs, StudioBookHeldArgs, StudioBreakLockArgs,
    StudioCheckoutArgs, StudioDeleteFactsArgs, StudioHeldProductionArgs, StudioListProjectsArgs,
    StudioProjectFactsArgs, StudioReleaseArgs, StudioReservationsArgs, StudioWristbandFactsArgs,
};
use crate::services::{
    audit,
    production::{self, WristbandFacts},
    studio_projects,
};

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioProjectDto {
    pub id: String,
    pub name: String,
    pub customer_id: Option<String>,
    pub sales_order_id: Option<String>,
    pub status: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioWristbandDto {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub material: String,
    pub quantity: u32,
    pub status: String,
}

pub(super) fn list_studio_projects(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListStudioProjectsArgs,
    clock: &dyn Clock,
) -> Result<Vec<StudioProjectDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(StudioDirectory::new(tx, &audit)
        .projects()?
        .into_iter()
        .map(|project| StudioProjectDto {
            id: project.id,
            name: project.name,
            customer_id: project.customer_id,
            sales_order_id: project.sales_order_id,
            status: project.status,
        })
        .collect())
}

pub(super) fn list_studio_wristbands(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ListStudioWristbandsArgs,
    clock: &dyn Clock,
) -> Result<Vec<StudioWristbandDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(StudioDirectory::new(tx, &audit)
        .wristbands()?
        .into_iter()
        .filter(|wristband| {
            args.project_id
                .as_deref()
                .is_none_or(|project| wristband.project_id == project)
        })
        .map(|wristband| StudioWristbandDto {
            id: wristband.id,
            project_id: wristband.project_id,
            name: wristband.name,
            material: wristband.material,
            quantity: wristband.quantity,
            status: wristband.status,
        })
        .collect())
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct ProductionTakenDto {
    /// Whether sheets were taken (`false`: the material is not stocked in sheets).
    pub taken: bool,
}

pub(super) fn studio_project_facts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioProjectFactsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    write_project_facts(StudioWriter::direct(actor)?, tx, args, clock)
}

/// The checkout belongs to the original request. An explicit review is
/// still recorded as a business decision by the Owner who applies it.
#[derive(Clone, Copy)]
pub(super) struct StudioWriter<'a> {
    pub checkout: &'a Actor,
    pub audited_by: &'a Actor,
}

impl<'a> StudioWriter<'a> {
    pub(super) fn direct(actor: Option<&'a Actor>) -> Result<Self, CommandError> {
        let actor = actor.ok_or_else(CommandError::signed_out)?;
        Ok(Self {
            checkout: actor,
            audited_by: actor,
        })
    }
}

pub(super) fn write_project_facts(
    writer: StudioWriter<'_>,
    tx: &Tx<'_>,
    args: StudioProjectFactsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(Some(writer.audited_by), clock)?;
    studio_projects::guard_facts(
        tx,
        &StudioDirectory::new(tx, &audit),
        writer.checkout,
        &args.id,
        false,
    )?;
    production::project_facts(
        tx,
        clock,
        &audit,
        ProjectRow {
            id: args.id,
            name: args.name,
            customer_id: args.customer_id,
            sales_order_id: args.sales_order_id,
            status: args.status,
            updated_at_ms: 0,
        },
    )
}

pub(super) fn replay_project(command: &str, body: &serde_json::Value) -> Option<String> {
    let field = match command {
        "studio_project_facts" => "id",
        "studio_wristband_facts"
        | "codes_register"
        | "codes_reserve_range"
        | "studio_checkout"
        | "studio_release" => "projectId",
        _ => return None,
    };
    body.get(field)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

fn wristband_project(tx: &Tx<'_>, id: &str) -> Result<Option<String>, CommandError> {
    let current = tx.query_opt(
        "SELECT project_id FROM studio.wristbands WHERE id = $1",
        &[&id],
    )?;
    if let Some(current) = current {
        return Ok(Some(current.try_get(0)?));
    }
    let projects = tx.query(
        "SELECT DISTINCT project_id FROM studio.issued_codes WHERE wristband_id = $1 AND status = 'active' LIMIT 2",
        &[&id],
    )?;
    match projects.as_slice() {
        [] => Ok(None),
        [project] => Ok(Some(project.try_get(0)?)),
        _ => Err(CommandError::conflict(
            "wristbandId",
            kemxtri_kernel::message::Message::new("error.rpc.idempotencyConflict"),
        )),
    }
}

pub(super) fn requires_legacy_studio_review(command: &str) -> bool {
    matches!(
        command,
        "studio_project_facts" | "studio_wristband_facts" | "studio_delete_facts" | "codes_retire"
    )
}

pub(crate) fn production_command(command: &str) -> bool {
    matches!(command, "production_event" | "production_return")
}

pub(super) struct LegacyStudioReplay<'a> {
    pub command: &'a str,
    pub key: &'a str,
    pub scope: &'a str,
    pub body: &'a serde_json::Value,
    pub fingerprint: &'a [u8],
}

pub(super) fn recover_legacy_studio_replay(
    tx: &Tx<'_>,
    actor: &Actor,
    clock: &dyn Clock,
    request: LegacyStudioReplay<'_>,
) -> Result<Option<String>, CommandError> {
    let audit = audit(Some(actor), clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    let binding: &[&(dyn postgres::types::ToSql + Sync)] =
        &[&actor.user_id, &request.key, &request.scope];
    if let Some(review) = tx.query_opt(
        "SELECT id::text, request_fingerprint, project_id, resolved_at IS NOT NULL
         FROM system.studio_legacy_replays WHERE user_id = $1 AND key = $2 AND scope = $3 FOR UPDATE",
        binding,
    )? {
        if review.try_get::<_, &[u8]>(1)? != request.fingerprint {
            return Err(studio_replay_conflict());
        }
        let project: Option<String> = review.try_get(2)?;
        if review.try_get(3)? {
            let project = project.as_deref().ok_or_else(studio_replay_conflict)?;
            if matches!(request.command, "studio_project_facts" | "studio_wristband_facts") {
                studio_projects::guard_facts(tx, &directory, actor, project, false)?;
            } else {
                studio_projects::guard_replay(tx, &directory, actor, project, false)?;
            }
            bind_legacy_replay(tx, actor, &request, vec![project])?;
            return Ok(None);
        }
        return Ok(Some(review.try_get(0)?));
    }

    let project = if request.command == "studio_delete_facts" {
        let args: StudioDeleteFactsArgs =
            serde_json::from_value(request.body.clone()).map_err(|_| studio_replay_conflict())?;
        match (args.wristband_id, args.project_id) {
            (None, None) => return Err(studio_replay_conflict()),
            (None, id) => id,
            (Some(id), project) => {
                let candidate = wristband_project(tx, &id)?;
                if candidate.is_some() && project.is_some() && candidate != project {
                    return Err(studio_replay_conflict());
                }
                request.body["sourceProjectId"]
                    .as_str()
                    .map(str::to_owned)
                    .or(candidate)
                    .or(project)
            }
        }
    } else if request.command == "codes_retire" {
        let args: CodesRetireArgs =
            serde_json::from_value(request.body.clone()).map_err(|_| studio_replay_conflict())?;
        wristband_project(tx, &args.wristband_id)?
    } else {
        let project =
            replay_project(request.command, request.body).ok_or_else(studio_replay_conflict)?;
        Some(project)
    };
    let row = tx.query_one(
        "INSERT INTO system.studio_legacy_replays (user_id, key, scope, request_fingerprint, project_hint, review_generation, required_project, origin_device_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id::text",
        &[&actor.user_id, &request.key, &request.scope, &request.fingerprint, &project,
          &project.as_deref().filter(|_| request.command != "codes_retire")
              .map(|project| legacy_generation(tx, request.command, request.body, project)).transpose()?,
          &if request.command == "studio_delete_facts" {
              request.body.get("sourceProjectId").or_else(|| request.body.get("projectId")).and_then(serde_json::Value::as_str)
          } else { None }, &actor.device_id],
    )?;
    let reference: String = row.try_get(0)?;
    let logged = reference.clone();
    tx.after_commit(move || {
        eprintln!("Studio review reference={logged} category=unproven_studio_ack")
    });
    Ok(Some(reference))
}

pub(crate) fn guard_wristband(tx: &Tx<'_>, id: &str) -> Result<(), CommandError> {
    tx.execute(
        "SELECT pg_advisory_xact_lock(hashtext('studio.wristband:' || $1))",
        &[&id],
    )?;
    Ok(())
}

pub(super) fn legacy_generation(
    tx: &Tx<'_>,
    command: &str,
    body: &serde_json::Value,
    project: &str,
) -> Result<serde_json::Value, CommandError> {
    let wristband = match command {
        "studio_wristband_facts" => body.get("id").and_then(serde_json::Value::as_str),
        "studio_delete_facts" => body.get("wristbandId").and_then(serde_json::Value::as_str),
        _ => None,
    };
    let deleting = command == "studio_delete_facts";
    let whole_project = deleting
        && body
            .get("projectId")
            .and_then(serde_json::Value::as_str)
            .is_some();
    Ok(tx.query_one(
        "WITH bands AS (
             SELECT id, project_id, xmin::text AS generation FROM studio.wristbands
             WHERE id = $2 OR ($3 AND project_id = $1) ORDER BY id
         )
         SELECT jsonb_build_object(
             'project', (SELECT xmin::text FROM studio.projects WHERE id = $1),
             'project_tombstone', (SELECT scope FROM studio.project_scope_tombstones WHERE project_id = $1),
             'project_epoch', (SELECT generation FROM audit.target_generations WHERE target_type = 'studio.projects'),
             'wristband_tombstone', (SELECT scope FROM studio.retirement_scope_tombstones WHERE wristband_id = $2),
             'wristband_epoch', (SELECT generation FROM audit.target_generations WHERE target_type = 'studio.wristbands' AND ($2 IS NOT NULL OR $3)),
             'checkout', (SELECT xmin::text FROM studio.locks WHERE $4 AND project_id = $1),
             'bands', (SELECT jsonb_agg(to_jsonb(bands) ORDER BY id) FROM bands),
             'bundles', (SELECT jsonb_agg(version ORDER BY version) FROM studio.bundles WHERE $3 AND project_id = $1),
             'codes', (SELECT jsonb_object_agg(audit_ref::text, xmin::text) FROM studio.issued_codes
                       WHERE status = 'active' AND (wristband_id = $2 OR ($3 AND project_id = $1)))
         )",
        &[&project, &wristband, &whole_project, &deleting],
    )?.try_get(0)?)
}

pub(super) fn guard_legacy_generation(
    tx: &Tx<'_>,
    actor: &Actor,
    command: &str,
    body: &serde_json::Value,
    project: &str,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let wristband = match command {
        "studio_wristband_facts" => body.get("id"),
        "studio_delete_facts" => body.get("wristbandId"),
        _ => None,
    }
    .and_then(serde_json::Value::as_str);
    if let Some(id) = wristband {
        guard_wristband_facts(tx, actor, id, project, clock)?;
    }
    let audit = audit(Some(actor), clock)?;
    studio_projects::guard_facts(
        tx,
        &StudioDirectory::new(tx, &audit),
        actor,
        project,
        command == "studio_delete_facts",
    )
}

fn bind_legacy_replay(
    tx: &Tx<'_>,
    actor: &Actor,
    request: &LegacyStudioReplay<'_>,
    projects: Vec<&str>,
) -> Result<(), CommandError> {
    tx.execute(
        "UPDATE system.idempotency SET request_fingerprint = $4, replay_projects = $5, status = 200
         WHERE user_id = $1 AND key = $2 AND scope = $3",
        &[
            &actor.user_id,
            &request.key,
            &request.scope,
            &request.fingerprint,
            &projects,
        ],
    )?;
    Ok(())
}

fn studio_replay_conflict() -> CommandError {
    CommandError::conflict(
        "idempotencyKey",
        kemxtri_kernel::message::Message::new("error.rpc.idempotencyConflict"),
    )
}

fn locked_wristband_project(tx: &Tx<'_>, id: &str) -> Result<Option<String>, CommandError> {
    tx.query_opt(
        "SELECT project_id FROM studio.wristbands WHERE id = $1 FOR UPDATE",
        &[&id],
    )?
    .map(|row| row.try_get(0).map_err(CommandError::from))
    .transpose()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn guard_replay(
    command: &str,
    tx: &Tx<'_>,
    actor: &Actor,
    clock: &dyn Clock,
    project: Option<&str>,
    deleted_project: Option<&str>,
    replay_projects: Option<Vec<String>>,
    fingerprinted: bool,
) -> Result<(), CommandError> {
    if matches!(command, "studio_delete_facts" | "codes_retire") {
        let Some(projects) = replay_projects.filter(|_| fingerprinted) else {
            return Err(CommandError::conflict(
                "idempotencyKey",
                kemxtri_kernel::message::Message::new("error.rpc.idempotencyConflict"),
            ));
        };
        let audit = audit(Some(actor), clock)?;
        let directory = StudioDirectory::new(tx, &audit);
        for project in projects {
            if command == "studio_delete_facts" {
                studio_projects::guard_facts(
                    tx,
                    &directory,
                    actor,
                    &project,
                    deleted_project == Some(&project),
                )?;
            } else {
                studio_projects::guard_replay(tx, &directory, actor, &project, false)?;
            }
        }
        return Ok(());
    }
    if !matches!(
        command,
        "studio_project_facts"
            | "studio_wristband_facts"
            | "codes_register"
            | "codes_reserve_range"
            | "studio_checkout"
            | "studio_release"
    ) {
        return Ok(());
    }
    if let Some(projects) = replay_projects.as_ref().filter(|_| fingerprinted) {
        let audit = audit(Some(actor), clock)?;
        let directory = StudioDirectory::new(tx, &audit);
        for project in projects {
            if matches!(command, "codes_register" | "codes_reserve_range") {
                studio_projects::guard_code_registration(&directory, actor, project)?;
            } else {
                studio_projects::guard_facts(tx, &directory, actor, project, false)?;
            }
        }
        return Ok(());
    }
    let Some(project) = project.filter(|_| fingerprinted) else {
        return Err(CommandError::conflict(
            "idempotencyKey",
            kemxtri_kernel::message::Message::new("error.rpc.idempotencyConflict"),
        ));
    };
    let audit = audit(Some(actor), clock)?;
    if matches!(command, "studio_project_facts" | "studio_wristband_facts") {
        return studio_projects::guard_facts(
            tx,
            &StudioDirectory::new(tx, &audit),
            actor,
            project,
            false,
        );
    }
    studio_projects::guard_replay(
        tx,
        &StudioDirectory::new(tx, &audit),
        actor,
        project,
        command == "studio_release",
    )
}

pub(super) fn studio_wristband_facts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioWristbandFactsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    wristband_facts_with_projects(StudioWriter::direct(actor)?, tx, args, clock).map(drop)
}

pub(super) fn guard_wristband_facts(
    tx: &Tx<'_>,
    actor: &Actor,
    id: &str,
    target: &str,
    clock: &dyn Clock,
) -> Result<Vec<String>, CommandError> {
    let origin: Option<String> = tx
        .query_opt(
            "SELECT project_id FROM studio.wristbands WHERE id = $1",
            &[&id],
        )?
        .map(|row| row.try_get(0))
        .transpose()?;
    let mut projects = vec![target.to_owned()];
    if let Some(project) = &origin
        && project != target
    {
        projects.push(project.clone());
    }
    projects.sort_unstable();
    let audit = audit(Some(actor), clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    for project in &projects {
        studio_projects::guard_facts(tx, &directory, actor, project, false)?;
    }
    guard_wristband(tx, id)?;
    if let Some(current) = locked_wristband_project(tx, id)?
        && !projects.contains(&current)
    {
        return Err(CommandError::conflict(
            "projectId",
            kemxtri_kernel::message::Message::new("error.studio.locked"),
        ));
    }
    Ok(projects)
}

pub(super) fn wristband_facts_with_projects(
    writer: StudioWriter<'_>,
    tx: &Tx<'_>,
    args: StudioWristbandFactsArgs,
    clock: &dyn Clock,
) -> Result<Vec<String>, CommandError> {
    let audit = audit(Some(writer.audited_by), clock)?;
    let projects = guard_wristband_facts(tx, writer.checkout, &args.id, &args.project_id, clock)?;
    production::wristband_facts(
        tx,
        clock,
        &audit,
        WristbandFacts {
            id: args.id,
            project_id: args.project_id,
            name: args.name,
            material: args.material,
            quantity: args.quantity,
            printed_last_row: args.printed_last_row,
            export_locked: args.export_locked,
            status: args.status,
            issued_codes: args.issued_codes,
            export_runs: args
                .export_runs
                .into_iter()
                .map(|run| production::ExportRunFacts {
                    id: run.id,
                    scope: run.scope,
                    first_row: run.first_row,
                    last_row: run.last_row,
                    first_sheet: run.first_sheet,
                    last_sheet: run.last_sheet,
                    generated_at_ms: run.generated_at_ms,
                })
                .collect(),
        },
    )?;
    Ok(projects)
}

pub(super) fn studio_delete_facts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioDeleteFactsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    delete_facts_with_projects(
        StudioWriter::direct(actor)?,
        tx,
        args,
        clock,
        false,
        None,
        false,
    )
    .map(drop)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WristbandDeleteProof {
    pub wristband_id: String,
    pub source_project_id: String,
    pub delete_root: String,
}

pub(super) enum DeleteEvidence {
    Empty,
    Stale,
    Proof(String),
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectDeleteProof {
    pub project_id: String,
    pub delete_root: String,
    pub delete_dependencies: std::collections::BTreeMap<String, String>,
}

pub(super) fn project_delete_proof(
    tx: &Tx<'_>,
    actor: &Actor,
    request: &ProjectDeleteProof,
    clock: &dyn Clock,
    applying: bool,
) -> Result<DeleteEvidence, CommandError> {
    let v4 = |key: &str| {
        uuid::Uuid::parse_str(key)
            .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == key)
    };
    if actor.device_id.is_none()
        || !v4(&request.delete_root)
        || !request
            .delete_dependencies
            .values()
            .all(|root| v4(root) && *root != request.delete_root)
    {
        return Err(super::http::invalid_arguments());
    }
    let audit = audit(Some(actor), clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    let project = &request.project_id;
    studio_projects::guard_facts(tx, &directory, actor, project, true)?;
    let state: serde_json::Value = tx.query_one(
        "SELECT jsonb_build_array(
           (SELECT xmin::text FROM studio.projects WHERE id = $1),
           (SELECT xmin::text FROM studio.locks WHERE project_id = $1),
           (SELECT jsonb_agg(xmin::text ORDER BY xmin::text) FROM studio.bundles WHERE project_id = $1),
           (SELECT generation FROM audit.target_generations WHERE target_type = 'studio.projects')
         )", &[project])?.try_get(0)?;
    let bands: Vec<String> = tx
        .query_one(
            "SELECT coalesce(array_agg(id), '{}') FROM studio.wristbands WHERE project_id = $1",
            &[project],
        )?
        .try_get(0)?;
    if state[0].is_null() && state[1].is_null() && state[2].is_null() && bands.is_empty() {
        return Ok(DeleteEvidence::Empty);
    }
    let registered: Vec<String> = tx
        .query_one(
            "SELECT coalesce(array_agg(DISTINCT wristband_id), '{}') FROM studio.issued_codes
         WHERE project_id = $1 AND status = 'active'",
            &[project],
        )?
        .try_get(0)?;
    if bands
        .iter()
        .chain(&registered)
        .any(|band| !request.delete_dependencies.contains_key(band))
    {
        return Ok(DeleteEvidence::Stale);
    }
    if applying {
        if !bands.is_empty() {
            return Ok(DeleteEvidence::Stale);
        }
        for (band, root) in &request.delete_dependencies {
            guard_wristband(tx, band)?;
            let completed: bool = tx.query_one(
                "SELECT EXISTS (SELECT 1 FROM system.studio_retirement_authority receipt
                 WHERE receipt.wristband_id = $1 AND receipt.delete_root = $2::text::uuid
                   AND receipt.project_id = $3 AND receipt.user_id = $4 AND receipt.device_id = $5
                   AND receipt.retirement_scope = $6 AND NOT EXISTS (
                       SELECT 1 FROM studio.issued_codes c
                       WHERE c.wristband_id = $1 AND c.status = 'active'
                         AND (c.project_id <> $3 OR receipt.generations ->> c.audit_ref::text IS DISTINCT FROM c.xmin::text)
                   ))",
                &[band, root, project, &actor.user_id, &actor.device_id, &retirement_scope(tx, band)?],
            )?.try_get(0)?;
            if !completed {
                return Ok(DeleteEvidence::Stale);
            }
        }
    }
    let material = serde_json::json!([
        actor.user_id,
        actor.device_id,
        project,
        state,
        request.delete_root,
        request.delete_dependencies
    ]);
    Ok(DeleteEvidence::Proof(hex::encode(
        super::http::rpc_fingerprint(tx, "studio_project_delete", &material)?,
    )))
}

/// A completed no-op can release its parent delete. Its empty generation
/// set can never authorize retirement of a code that is registered later.
pub(super) fn record_empty_delete(
    tx: &Tx<'_>,
    actor: &Actor,
    id: &str,
    project: &str,
    root: uuid::Uuid,
) -> Result<(), CommandError> {
    tx.execute(
        "INSERT INTO system.studio_retirement_authority
           (wristband_id, project_id, user_id, device_id, generations, delete_root, retirement_scope)
         VALUES ($1, $2, $3, $4, '{}'::jsonb, $5::text::uuid, $6)
         ON CONFLICT (wristband_id, delete_root) DO NOTHING",
        &[&id, &project, &actor.user_id, &actor.device_id, &root.to_string(), &retirement_scope(tx, id)?],
    )?;
    Ok(())
}

/// Capture the generation selected for deletion while it still belongs to the
/// originating project. The receipt root and device cannot be substituted.
pub(super) fn wristband_delete_proof(
    tx: &Tx<'_>,
    actor: &Actor,
    request: &WristbandDeleteProof,
    clock: &dyn Clock,
) -> Result<DeleteEvidence, CommandError> {
    let id = &request.wristband_id;
    let project = &request.source_project_id;
    let root = uuid::Uuid::parse_str(&request.delete_root)
        .ok()
        .filter(|root| root.get_version_num() == 4)
        .ok_or_else(super::http::invalid_arguments)?;
    if actor.device_id.is_none() {
        return Err(super::http::invalid_arguments());
    }
    let audit = audit(Some(actor), clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    studio_projects::guard_facts(tx, &directory, actor, project, true)?;
    guard_wristband(tx, id)?;
    // Prefer live facts. If registration arrived first, every active code
    // must still be registered to the requested project.
    if let Some(current) = locked_wristband_project(tx, id)? {
        if current != *project {
            return Ok(DeleteEvidence::Stale);
        }
    } else {
        let projects: Vec<String> = tx
            .query_one(
                "SELECT coalesce(array_agg(DISTINCT project_id), '{}')
             FROM studio.issued_codes WHERE wristband_id = $1 AND status = 'active'",
                &[id],
            )?
            .try_get(0)?;
        if projects.is_empty() {
            return Ok(DeleteEvidence::Empty);
        }
        if projects != [project.clone()] {
            return Ok(DeleteEvidence::Stale);
        }
    }
    let scope = retirement_scope(tx, id)?;
    let checkout: Option<String> = tx
        .query_opt(
            "SELECT xmin::text FROM studio.locks WHERE project_id = $1",
            &[project],
        )?
        .map(|row| row.try_get(0))
        .transpose()?;
    let codes: serde_json::Value = tx
        .query_one(
            "SELECT coalesce(jsonb_object_agg(audit_ref::text, xmin::text), '{}'::jsonb)
         FROM studio.issued_codes WHERE wristband_id = $1 AND status = 'active'",
            &[id],
        )?
        .try_get(0)?;
    let material = serde_json::json!([
        actor.user_id,
        actor.device_id,
        id,
        project,
        checkout,
        scope,
        root.to_string(),
        codes
    ]);
    Ok(DeleteEvidence::Proof(hex::encode(
        super::http::rpc_fingerprint(tx, "studio_wristband_delete", &material)?,
    )))
}

pub(super) fn delete_facts_with_projects(
    writer: StudioWriter<'_>,
    tx: &Tx<'_>,
    args: StudioDeleteFactsArgs,
    clock: &dyn Clock,
    permit_registry_only: bool,
    receipt: Option<uuid::Uuid>,
    verified_project: bool,
) -> Result<Vec<String>, CommandError> {
    let audit = audit(Some(writer.audited_by), clock)?;
    let actor = writer.checkout;
    let directory = StudioDirectory::new(tx, &audit);
    let device = actor.device_id.as_deref().unwrap_or_default();
    if let Some(id) = args.project_id.as_deref() {
        if args.wristband_id.is_some() {
            return Err(super::http::invalid_arguments());
        }
        studio_projects::guard_facts(tx, &directory, actor, id, true)?;
        if !verified_project {
            let exists: bool = tx.query_one(
                "SELECT EXISTS (SELECT 1 FROM studio.projects WHERE id = $1
                 UNION ALL SELECT 1 FROM studio.bundles WHERE project_id = $1
                 UNION ALL SELECT 1 FROM studio.locks WHERE project_id = $1
                 UNION ALL SELECT 1 FROM studio.issued_codes WHERE project_id = $1 AND status = 'active'
                 UNION ALL SELECT 1 FROM studio.export_runs WHERE project_id = $1)", &[&id],
            )?.try_get(0)?;
            if exists {
                return Err(CommandError::conflict(
                    "projectId",
                    kemxtri_kernel::message::Message::new("error.studio.deleteProofRequired"),
                ));
            }
            return Ok(vec![id.to_owned()]);
        }
    }
    let mut projects = Vec::new();
    let mut wristband = None;
    let mut authorized_band = None;
    if let Some(id) = args.wristband_id.as_deref() {
        let project = wristband_project(tx, id)?;
        if let Some(project) = &project {
            studio_projects::guard_facts(tx, &directory, actor, project, true)?;
            projects.push(project.clone());
        }
        guard_wristband(tx, id)?;
        let locked = locked_wristband_project(tx, id)?;
        if locked.is_some() && locked != project {
            return Err(CommandError::conflict(
                "projectId",
                kemxtri_kernel::message::Message::new("error.studio.locked"),
            ));
        }
        wristband = locked.as_ref().map(|_| id);
        authorized_band = locked
            .or(if permit_registry_only { project } else { None })
            .map(|project| (id, project));
    }
    let project = args.project_id.as_deref();
    if let Some(id) = project
        && !projects.iter().any(|project| project == id)
    {
        projects.push(id.to_owned());
    }
    let mut authorized = Vec::new();
    let receipt = receipt.map(|receipt| receipt.to_string());
    if let Some((id, project)) = &authorized_band {
        authorized = tx.query(
            "INSERT INTO system.studio_retirement_authority
               (wristband_id, project_id, user_id, device_id, generations, delete_root)
             SELECT $1, $2, $3, $4, coalesce(jsonb_object_agg(audit_ref::text, xmin::text), '{}'::jsonb), $5::text::uuid
             FROM studio.issued_codes WHERE wristband_id = $1 AND project_id = $2 AND status = 'active'
             ON CONFLICT (wristband_id, delete_root) DO UPDATE SET
               project_id = EXCLUDED.project_id, user_id = EXCLUDED.user_id,
               device_id = EXCLUDED.device_id, generations = EXCLUDED.generations
             WHERE EXCLUDED.delete_root IS NULL
             RETURNING wristband_id",
            &[&id, &project, &actor.user_id, &device, &receipt],
        )?;
    }
    if let Some(id) = project {
        authorized.extend(tx.query(
            "INSERT INTO system.studio_retirement_authority (wristband_id, project_id, user_id, device_id, generations)
             SELECT id, w.project_id, $2, $3, (SELECT coalesce(jsonb_object_agg(c.audit_ref::text, c.xmin::text), '{}'::jsonb)
                 FROM studio.issued_codes c WHERE c.wristband_id=w.id AND c.project_id=w.project_id AND c.status='active')
             FROM studio.wristbands w WHERE w.project_id = $1 ORDER BY w.id FOR UPDATE
             ON CONFLICT (wristband_id, delete_root) DO UPDATE SET project_id = EXCLUDED.project_id,
             user_id = EXCLUDED.user_id, device_id = EXCLUDED.device_id,
             generations = EXCLUDED.generations
             RETURNING wristband_id",
            &[&id, &actor.user_id, &device],
        )?);
    }
    production::delete_facts(tx, clock, &audit, wristband, project)?;
    for row in authorized {
        let id: &str = row.try_get(0)?;
        let scope = retirement_scope(tx, id)?;
        tx.execute(
            "UPDATE system.studio_retirement_authority SET retirement_scope = $2
             WHERE wristband_id = $1 AND delete_root IS NOT DISTINCT FROM $3::text::uuid",
            &[&id, &scope, &receipt],
        )?;
    }
    Ok(projects)
}

pub(super) fn production_take(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ProductionTakeArgs,
    clock: &dyn Clock,
) -> Result<ProductionTakenDto, CommandError> {
    let audit = audit(actor, clock)?;
    let taken = production::take(
        tx,
        clock,
        &audit,
        &args.wristband_id,
        &args.material,
        args.sheets,
        &args.reference,
        &args.run_key,
    )?;
    Ok(ProductionTakenDto { taken })
}

pub(super) fn production_return(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ProductionReturnArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    production::give_back(tx, clock, &audit, &args.run_key)
}

// ---- shared projects ------------------------------------------------------

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioLockDto {
    pub user_id: String,
    /// The holder's name.
    pub name: String,
    pub device_id: String,
    pub device_name: String,
    pub since_ms: f64,
    pub base_version: u32,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioSharedProjectDto {
    pub id: String,
    pub name: String,
    pub customer_id: Option<String>,
    pub sales_order_id: Option<String>,
    pub status: String,
    /// The newest checked-in bundle; `None` until the first check-in.
    pub latest_version: Option<u32>,
    pub latest_at_ms: Option<f64>,
    pub lock: Option<StudioLockDto>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioCheckoutDto {
    /// The bundle version to download.
    pub version: u32,
}

pub(super) fn studio_list_projects(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: StudioListProjectsArgs,
    clock: &dyn Clock,
) -> Result<Vec<StudioSharedProjectDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(studio_projects::list(tx, &audit)?
        .into_iter()
        .map(|shared| StudioSharedProjectDto {
            id: shared.project.id,
            name: shared.project.name,
            customer_id: shared.project.customer_id,
            sales_order_id: shared.project.sales_order_id,
            status: shared.project.status,
            latest_version: shared.latest.as_ref().map(|bundle| bundle.version as u32),
            latest_at_ms: shared.latest.map(|bundle| bundle.created_at_ms as f64),
            lock: shared.lock.map(|(lock, name)| StudioLockDto {
                user_id: lock.user_id,
                name,
                device_id: lock.device_id,
                device_name: lock.device_name,
                since_ms: lock.since_ms as f64,
                base_version: lock.base_version as u32,
            }),
        })
        .collect())
}

pub(super) fn studio_checkout(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioCheckoutArgs,
    clock: &dyn Clock,
) -> Result<StudioCheckoutDto, CommandError> {
    let audit = audit(actor, clock)?;
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    let version = studio_projects::checkout(
        tx,
        clock,
        &audit,
        actor,
        &args.project_id,
        &args.device_name,
    )?;
    Ok(StudioCheckoutDto {
        version: version as u32,
    })
}

pub(super) fn studio_release(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioReleaseArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    studio_projects::release(tx, &audit, actor, &args.project_id)
}

pub(super) fn studio_break_lock(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioBreakLockArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    studio_projects::break_lock(tx, &audit, actor, &args.project_id)
}

// ---- offline production -----------------------------------------------------

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct ProductionEventDto {
    /// The stock was short, so the run waits for an Owner under Held production.
    pub held: bool,
}

pub(super) fn production_event(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ProductionEventArgs,
    clock: &dyn Clock,
) -> Result<ProductionEventDto, CommandError> {
    let audit = audit(actor, clock)?;
    let outcome = production::event(
        tx,
        clock,
        &audit,
        &args.wristband_id,
        &args.material,
        args.sheets,
        &args.reference,
        &args.run_key,
        args.printed_at_ms as i64,
    )?;
    Ok(ProductionEventDto { held: outcome.held })
}

pub(super) enum ProductionReplay {
    New,
    Recorded(ProductionEventDto),
    NeedsReview(ProductionEventDto),
}

pub(super) fn replay_production_event(
    tx: &Tx<'_>,
    user: &str,
    args: &ProductionEventArgs,
    digest: &[u8],
    clock: &dyn Clock,
    confirming_archive: bool,
) -> Result<ProductionReplay, CommandError> {
    let audit = Audit::new(user, clock.now_unix_ms());
    let directory = StudioDirectory::new(tx, &audit);
    directory.guard_run(&args.run_key)?;
    if let Some(report) = tx.query_opt(
        "SELECT user_id, request_fingerprint, (body->>'held')::boolean FROM system.studio_production_reports WHERE run_key = $1",
        &[&args.run_key],
    )? {
        if report.try_get::<_, &str>(0)? != user || report.try_get::<_, &[u8]>(1)? != digest {
            return Err(studio_replay_conflict());
        }
        return Ok(ProductionReplay::Recorded(ProductionEventDto {
            held: report.try_get(2)?,
        }));
    }
    let Some(run) = directory.production_run(&args.run_key)? else {
        return Ok(ProductionReplay::New);
    };
    if run.returned && run.printed_at_ms.is_none() {
        return Err(CommandError::conflict(
            "runKey",
            kemxtri_kernel::message::Message::new("error.studio.runReturned"),
        ));
    }
    if run.wristband_id != args.wristband_id
        || run.material != args.material
        || run.sheets != args.sheets
        || run.printed_at_ms != Some(args.printed_at_ms as i64)
    {
        return Err(studio_replay_conflict());
    }
    let history = tx.query_one(
        "SELECT coalesce(bool_or(actor_id = $2 AND action = 'insert' AND reason = 'production_event'), false),
                coalesce(bool_or(action = 'update' AND reason = 'studio_book_held'), false)
         FROM audit.audit_logs WHERE target_type = 'studio.production_runs' AND target_ref->>'run_key' = $1",
        &[&args.run_key, &user],
    )?;
    if !history.try_get::<_, bool>(0)? {
        return Err(studio_replay_conflict());
    }
    let reply = ProductionEventDto {
        held: run.held_reason.is_some() || history.try_get(1)?,
    };
    let truncated = run.item_id.is_some()
        && run.reference.chars().count() == kemxtri_inventory::STOCK_REFERENCE_MAX;
    let matches_reference = if truncated {
        args.reference.starts_with(&run.reference)
    } else {
        args.reference == run.reference
    };
    if confirming_archive && !matches_reference {
        return Err(studio_replay_conflict());
    }
    if !truncated && matches_reference {
        return Ok(ProductionReplay::Recorded(reply));
    }
    if let Some(movement) = run.movement_id.as_deref()
        && let Some(entry) = tx.query_opt(
            "SELECT memo FROM finance.entries WHERE source = 'production' AND source_id = $1
             AND reversal_of IS NULL AND NOT deleted",
            &[&movement],
        )?
    {
        // The journal retains the suffix beyond the inventory limit, but strips
        // surrounding whitespace. A matching memo cannot authenticate the raw request.
        let memo: &str = entry.try_get(0)?;
        if memo != args.reference.trim() {
            return Err(studio_replay_conflict());
        }
        return Ok(ProductionReplay::NeedsReview(reply));
    }
    if truncated && matches_reference {
        return Ok(ProductionReplay::NeedsReview(reply));
    }
    Err(studio_replay_conflict())
}

pub(super) fn open_production_review(
    tx: &Tx<'_>,
    user: &str,
    key: &str,
    scope: &str,
    existing_run: Option<&str>,
) -> Result<String, CommandError> {
    if let Some(row) = tx.query_opt(
        "SELECT id::text FROM system.studio_legacy_replays WHERE user_id = $1 AND key = $2 AND scope = $3",
        &[&user, &key, &scope],
    )? {
        return Ok(row.try_get(0)?);
    }
    let reference: String = tx
        .query_one(
            "INSERT INTO system.studio_legacy_replays (user_id, key, scope, review_generation)
             VALUES ($1, $2, $3, CASE WHEN $4::text IS NOT NULL
                                     THEN jsonb_build_object('productionRunKey', $4) END)
             RETURNING id::text",
            &[&user, &key, &scope, &existing_run],
        )?
        .try_get(0)?;
    let logged = reference.clone();
    tx.after_commit(move || {
        eprintln!("Studio review reference={logged} category=unproven_production_ack")
    });
    Ok(reference)
}

pub(crate) fn resolve_production_review(
    tx: &Tx<'_>,
    owner: &Actor,
    reference: &str,
    reason: &str,
    mut request: serde_json::Value,
    apply: bool,
) -> Result<bool, CommandError> {
    // As on a retry, lock the claim before the review. The claim owns the binding.
    let Some(claim) = tx.query_opt(
        "SELECT i.user_id, i.key, i.scope, i.command, i.status, i.body, i.request_fingerprint,
                r.review_generation->>'productionRunKey'
         FROM system.studio_legacy_replays r JOIN system.idempotency i USING (user_id, key, scope)
         WHERE r.id = $1::text::uuid AND r.resolved_at IS NULL AND NOT i.result_expired FOR UPDATE OF i",
        &[&reference],
    )? else { return Ok(false); };
    let user: &str = claim.try_get(0)?;
    let key: &str = claim.try_get(1)?;
    let scope: &str = claim.try_get(2)?;
    let command: &str = claim.try_get(3)?;
    if !production_command(command) || !request.is_object() {
        return Ok(false);
    }
    let existing_run: Option<&str> = claim.try_get(7)?;
    if existing_run.is_some_and(|run| request["runKey"].as_str() != Some(run))
        || (apply
            && (existing_run.is_some()
                || outbox_operation(key).is_some_and(|root| root.get_version_num() == 4)))
    {
        return Ok(false);
    }
    request.sort_all_objects();
    let digest = super::http::rpc_fingerprint(tx, command, &request)?;
    let status: i32 = claim.try_get(4)?;
    let stored: Option<&[u8]> = claim.try_get(6)?;
    if (status != 0 && status != 200) || stored.is_some_and(|stored| stored != digest) {
        return Ok(false);
    }
    let clock = kemxtri_kernel::clock::SystemClock;
    let outcome = legacy_production_outcome(tx, user, &clock, command, &request, &digest)?;
    let reply = if apply {
        if status != 0 || outcome.is_some() {
            return Ok(false);
        }
        let audit = Audit::new(&owner.user_id, clock.now_unix_ms());
        audit.set_context(tx, "studio_legacy_review_apply")?;
        if command == "production_event" {
            let args = ProductionEventArgs::deserialize(&request)
                .map_err(|_| super::http::invalid_arguments())?;
            serde_json::json!(production_event(Some(owner), tx, args, &clock)?)
        } else {
            let args = ProductionReturnArgs::deserialize(&request)
                .map_err(|_| super::http::invalid_arguments())?;
            production_return(Some(owner), tx, args, &clock)?;
            serde_json::Value::Null
        }
    } else if let Some(reply) = outcome {
        reply
    } else {
        return Ok(false);
    };
    if status == 200 && claim.try_get::<_, serde_json::Value>(5)? != reply {
        return Ok(false);
    }
    if command == "production_event" {
        let run_key = request["runKey"]
            .as_str()
            .ok_or_else(super::http::invalid_arguments)?;
        record_production_report(tx, run_key, user, &digest, &reply)?;
    }
    if tx.execute(
        "UPDATE system.studio_legacy_replays SET request_fingerprint = $2, resolved_at = clock_timestamp(),
         resolved_by = $3, resolution_reason = $4 WHERE id = $1::text::uuid AND resolved_at IS NULL",
        &[&reference, &digest.as_slice(), &owner.user_id, &reason],
    )? != 1 {
        return Err(studio_replay_conflict());
    }
    tx.execute(
        "UPDATE system.idempotency SET status = 200, body = $4, request_fingerprint = $5
         WHERE user_id = $1 AND key = $2 AND scope = $3",
        &[&user, &key, &scope, &reply, &digest.as_slice()],
    )?;
    Ok(true)
}

pub(super) fn record_production_report(
    tx: &Tx<'_>,
    run_key: &str,
    user: &str,
    digest: &[u8],
    reply: &serde_json::Value,
) -> Result<(), CommandError> {
    tx.execute(
        "INSERT INTO system.studio_production_reports (run_key, user_id, request_fingerprint, body)
         VALUES ($1, $2, $3, $4) ON CONFLICT (run_key) DO NOTHING",
        &[&run_key, &user, &digest, &reply],
    )?;
    Ok(())
}

fn legacy_production_outcome(
    tx: &Tx<'_>,
    user: &str,
    clock: &dyn Clock,
    command: &str,
    request: &serde_json::Value,
    fingerprint: &[u8],
) -> Result<Option<serde_json::Value>, CommandError> {
    if command == "production_event" {
        let args = ProductionEventArgs::deserialize(request)
            .map_err(|_| super::http::invalid_arguments())?;
        match replay_production_event(tx, user, &args, fingerprint, clock, true)? {
            ProductionReplay::Recorded(report) | ProductionReplay::NeedsReview(report) => {
                Ok(Some(serde_json::json!(report)))
            }
            ProductionReplay::New => Ok(None),
        }
    } else {
        let args = ProductionReturnArgs::deserialize(request)
            .map_err(|_| super::http::invalid_arguments())?;
        let audit = Audit::new(user, clock.now_unix_ms());
        let directory = StudioDirectory::new(tx, &audit);
        directory.guard_run(&args.run_key)?;
        Ok(directory
            .production_run(&args.run_key)?
            .is_some_and(|run| run.returned)
            .then_some(serde_json::Value::Null))
    }
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct StudioReservationDto {
    pub wristband_id: String,
    pub material: String,
    /// Sheets reserved for the wristband.
    pub sheets: u32,
    /// The material is followed in sheets; otherwise printing is not limited.
    pub tracked: bool,
}

pub(super) fn studio_reservations(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioReservationsArgs,
    clock: &dyn Clock,
) -> Result<Vec<StudioReservationDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(
        production::reservations(tx, clock, &audit, &args.wristband_ids)?
            .into_iter()
            .map(|found| StudioReservationDto {
                wristband_id: found.wristband_id,
                material: found.material,
                sheets: found.sheets,
                tracked: found.tracked,
            })
            .collect(),
    )
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct HeldRunDto {
    pub run_key: String,
    pub wristband_id: String,
    pub wristband_name: String,
    pub project_name: String,
    pub material: String,
    pub sheets: u32,
    pub reference: String,
    pub printed_at_ms: Option<f64>,
    /// Why it is held (a message key).
    pub reason: String,
}

pub(super) fn studio_held_production(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: StudioHeldProductionArgs,
    clock: &dyn Clock,
) -> Result<Vec<HeldRunDto>, CommandError> {
    let audit = audit(actor, clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    let mut held = Vec::new();
    for run in production::held(tx, &audit)? {
        let wristband = directory.wristband(&run.wristband_id)?;
        let project = match &wristband {
            Some(wristband) => directory.project(&wristband.project_id)?,
            None => None,
        };
        held.push(HeldRunDto {
            wristband_name: wristband
                .map(|wristband| wristband.name)
                .unwrap_or_default(),
            project_name: project.map(|project| project.name).unwrap_or_default(),
            run_key: run.run_key,
            wristband_id: run.wristband_id,
            material: run.material,
            sheets: run.sheets,
            reference: run.reference,
            printed_at_ms: run.printed_at_ms.map(|ms| ms as f64),
            reason: run
                .held_reason
                .unwrap_or_else(|| "error.inventory.insufficientStock".to_owned()),
        });
    }
    Ok(held)
}

pub(super) fn studio_book_held(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioBookHeldArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    production::book_held(tx, clock, &audit, &args.run_key)
}

// ---- the code registry --------------------------------------------------------

/// The most codes one call may carry.
const MAX_CODES_PER_CALL: usize = 20_000;

fn registry_args(codes: &[String]) -> Result<(), CommandError> {
    if codes.len() > MAX_CODES_PER_CALL
        || codes
            .iter()
            .any(|code| code.is_empty() || code.len() > 3_000 || code.contains('\0'))
    {
        return Err(CommandError::validation(
            "codes",
            kemxtri_kernel::message::Message::new("error.rpc.invalidArguments"),
        ));
    }
    Ok(())
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct CodesTakenDto {
    /// Codes that another wristband already has (none of them was registered).
    pub taken: Vec<String>,
}

pub(super) fn codes_register(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesRegisterArgs,
    clock: &dyn Clock,
) -> Result<CodesTakenDto, CommandError> {
    codes_register_with_projects(actor, tx, args, clock).map(|(result, _)| result)
}

pub(super) fn codes_register_with_projects(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesRegisterArgs,
    clock: &dyn Clock,
) -> Result<(CodesTakenDto, Vec<String>), CommandError> {
    let audit = audit(actor, clock)?;
    if !matches!(args.source.as_str(), "generated" | "imported" | "manual") {
        return Err(CommandError::validation(
            "source",
            kemxtri_kernel::message::Message::new("error.rpc.invalidArguments"),
        ));
    }
    registry_args(&args.codes)?;
    let directory = StudioDirectory::new(tx, &audit);
    let projects = guard_registration(
        tx,
        &directory,
        actor.ok_or_else(CommandError::signed_out)?,
        &args.wristband_id,
        &args.project_id,
        &args.codes,
    )?;
    let taken = directory.register_codes(
        &args.wristband_id,
        &args.project_id,
        &args.source,
        &args.codes,
        clock.now_unix_ms(),
    )?;
    Ok((CodesTakenDto { taken }, projects))
}

fn registry_projects(tx: &Tx<'_>, id: &str, codes: &[String]) -> Result<Vec<String>, CommandError> {
    Ok(tx
        .query(
            "SELECT project_id FROM studio.wristbands WHERE id = $1
         UNION SELECT project_id FROM studio.issued_codes WHERE wristband_id = $1 AND code = ANY($2)
         ORDER BY project_id",
            &[&id, &codes],
        )?
        .iter()
        .map(|row| row.try_get(0))
        .collect::<Result<_, _>>()?)
}

fn guard_registration(
    tx: &Tx<'_>,
    directory: &StudioDirectory<'_, '_>,
    actor: &Actor,
    id: &str,
    destination: &str,
    codes: &[String],
) -> Result<Vec<String>, CommandError> {
    let mut projects = registry_projects(tx, id, codes)?;
    if !projects.iter().any(|project| project == destination) {
        projects.push(destination.to_owned());
        projects.sort_unstable();
    }
    for project in &projects {
        studio_projects::guard_code_registration(directory, actor, project)?;
    }
    guard_wristband(tx, id)?;
    if registry_projects(tx, id, codes)?
        .iter()
        .any(|project| !projects.contains(project))
    {
        return Err(retirement_scope_changed());
    }
    Ok(projects)
}

fn retirement_scope_changed() -> CommandError {
    CommandError::conflict(
        "projectId",
        kemxtri_kernel::message::Message::new("error.studio.locked"),
    )
}

pub(super) fn codes_retire(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesRetireArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    retire_codes_with_projects(actor, tx, args, clock).map(drop)
}

pub(super) fn retire_codes_with_projects(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesRetireArgs,
    clock: &dyn Clock,
) -> Result<Vec<String>, CommandError> {
    retire_codes_with_receipt(actor, tx, args, clock, None)
}

pub(super) fn retire_codes_with_receipt(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesRetireArgs,
    clock: &dyn Clock,
    receipt: Option<&DeleteReceipt>,
) -> Result<Vec<String>, CommandError> {
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    let codes = match args.codes {
        Some(codes) => {
            registry_args(&codes)?;
            codes
        }
        None => proven_deleted_codes(&args.wristband_id, tx, actor, clock, receipt)?
            .ok_or_else(studio_replay_conflict)?,
    };
    retire_authorized(actor, tx, &args.wristband_id, Some(&codes), clock)
}

fn retire_authorized(
    actor: &Actor,
    tx: &Tx<'_>,
    id: &str,
    codes: Option<&[String]>,
    clock: &dyn Clock,
) -> Result<Vec<String>, CommandError> {
    let audit = audit(Some(actor), clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    let projects = lock_retirement_scope(tx, &directory, actor, id, codes, None)?;
    let rows = tx.query(
        "SELECT code, project_id, status = 'active' FROM studio.issued_codes WHERE wristband_id = $1
           AND (($2::text[] IS NULL AND status = 'active') OR code = ANY($2)) ORDER BY code FOR UPDATE",
        &[&id, &codes],
    )?;
    let mut active = Vec::with_capacity(rows.len());
    for row in rows {
        let mapped: &str = row.try_get(1)?;
        if !projects.iter().any(|project| project == mapped) {
            return Err(retirement_scope_changed());
        }
        if row.try_get(2)? {
            active.push(row.try_get(0)?);
        }
    }
    directory.retire_codes(id, Some(&active), clock.now_unix_ms())?;
    Ok(projects)
}

fn lock_retirement_scope(
    tx: &Tx<'_>,
    directory: &StudioDirectory<'_, '_>,
    actor: &Actor,
    id: &str,
    codes: Option<&[String]>,
    root: Option<&str>,
) -> Result<Vec<String>, CommandError> {
    let project_scope = tx.query(
        "SELECT project_id FROM studio.wristbands WHERE id = $1
         UNION SELECT project_id FROM studio.issued_codes WHERE wristband_id = $1
           AND (($2::text[] IS NULL AND status = 'active') OR code = ANY($2))
         UNION SELECT project_id FROM system.studio_retirement_authority WHERE wristband_id = $1
           AND user_id = $3 AND device_id = $4 AND coalesce(cardinality($2::text[]), 0) = 0
           AND delete_root IS NOT DISTINCT FROM $5::text::uuid
         ORDER BY project_id",
        &[
            &id,
            &codes,
            &actor.user_id,
            &actor.device_id.as_deref().unwrap_or_default(),
            &root,
        ],
    )?;
    let projects = project_scope
        .iter()
        .map(|row| row.try_get(0))
        .collect::<Result<Vec<String>, _>>()?;
    guard_retirement_scope(tx, directory, actor, &projects)?;
    guard_wristband(tx, id)?;
    if locked_wristband_project(tx, id)?.is_some_and(|project| !projects.contains(&project)) {
        return Err(retirement_scope_changed());
    }
    Ok(projects)
}

fn guard_retirement_scope(
    tx: &Tx<'_>,
    directory: &StudioDirectory<'_, '_>,
    actor: &Actor,
    projects: &[String],
) -> Result<(), CommandError> {
    for project in projects {
        studio_projects::guard_replay(tx, directory, actor, project, false)?;
    }
    Ok(())
}

pub(super) struct RetirementReplay {
    operation: String,
    fresh: bool,
    args: CodesRetireArgs,
    proof: Option<String>,
    keep: Vec<String>,
    review_only: bool,
    receipt: Option<DeleteReceipt>,
}

#[derive(Clone, serde::Serialize)]
pub(super) struct DeleteReceipt {
    project: String,
    root: String,
}

impl DeleteReceipt {
    pub(super) fn from_request(body: &serde_json::Value) -> Option<Self> {
        let project = body["sourceProjectId"].as_str()?.to_owned();
        let root = uuid::Uuid::parse_str(body["deleteRoot"].as_str()?).ok()?;
        (root.get_version_num() == 4).then(|| Self {
            project,
            root: root.to_string(),
        })
    }
}

pub(super) enum RetirementPlan {
    Execute,
    Dismissed(Vec<String>),
    Review(String),
}

pub(super) fn outbox_operation(key: &str) -> Option<uuid::Uuid> {
    let (root, suffix) = key.strip_prefix("ob-")?.rsplit_once('-')?;
    if root.len() != 36 || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    suffix.parse::<u64>().ok()?;
    uuid::Uuid::parse_str(root).ok()
}

impl RetirementReplay {
    pub(super) fn from_request(key: &str, body: &serde_json::Value) -> Option<Self> {
        let operation = outbox_operation(key)?;
        let args = serde_json::from_value(body.clone()).ok()?;
        Some(Self {
            operation: operation.to_string(),
            fresh: operation.get_version_num() == 4,
            args,
            proof: body
                .get("generationProof")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned),
            keep: body
                .get("keepCodes")
                .and_then(|codes| serde_json::from_value(codes.clone()).ok())
                .unwrap_or_default(),
            review_only: body["reviewOnly"].as_bool().unwrap_or_default(),
            receipt: DeleteReceipt::from_request(body),
        })
    }

    pub(super) fn wristband_id(&self) -> &str {
        &self.args.wristband_id
    }

    pub(super) fn intent_body(&self) -> serde_json::Value {
        let mut codes = self.args.codes.clone();
        if let Some(codes) = &mut codes {
            codes.sort_unstable();
            codes.dedup();
        }
        let mut intent = serde_json::json!([self.args.wristband_id, codes, self.proof]);
        if !self.keep.is_empty()
            && let Some(fields) = intent.as_array_mut()
        {
            let mut keep = self.keep.clone();
            keep.sort_unstable();
            keep.dedup();
            fields.push(serde_json::json!(keep));
        }
        if let Some(receipt) = &self.receipt
            && let Some(fields) = intent.as_array_mut()
        {
            fields.push(serde_json::json!(receipt));
        }
        intent
    }

    pub(super) fn plan(
        &self,
        tx: &Tx<'_>,
        actor: &Actor,
        clock: &dyn Clock,
        fingerprint: &[u8],
    ) -> Result<RetirementPlan, CommandError> {
        let user = &actor.user_id;
        let wristband = &self.args.wristband_id;
        let intent = tx.query_one(
            "INSERT INTO system.studio_retirements (user_id, operation_id, wristband_id, intent_fingerprint)
             VALUES ($1, $2::text::uuid, $3, $4)
             ON CONFLICT (user_id, operation_id) DO UPDATE SET operation_id = EXCLUDED.operation_id
             RETURNING id::text, wristband_id, resolved_at IS NOT NULL, intent_fingerprint, review_opened_at IS NOT NULL, replay_projects",
            &[&user, &self.operation, wristband, &fingerprint],
        )?;
        let reference: String = intent.try_get(0)?;
        let resolved: bool = intent.try_get(2)?;
        if intent.try_get::<_, &str>(1)? != wristband
            || (!resolved && intent.try_get::<_, &[u8]>(3)? != fingerprint)
        {
            return Err(CommandError::conflict(
                "idempotencyKey",
                kemxtri_kernel::message::Message::new("error.rpc.idempotencyConflict"),
            ));
        }
        if resolved {
            let projects: Vec<String> = intent.try_get(5)?;
            let audit = audit(Some(actor), clock)?;
            guard_retirement_scope(tx, &StudioDirectory::new(tx, &audit), actor, &projects)?;
            return Ok(RetirementPlan::Dismissed(projects));
        }
        if intent.try_get(4)? {
            return Ok(RetirementPlan::Review(reference));
        }
        let fresh_generation = if !self.fresh || self.review_only {
            false
        } else if self.args.codes.is_none() {
            self.receipt.is_some()
                && proven_deleted_codes(wristband, tx, actor, clock, self.receipt.as_ref())?
                    .is_some()
        } else if let Some(proof) = self.proof.as_deref() {
            let generations = retirement_generations(tx, actor, &self.args, clock)?;
            generations.matches(tx, actor, wristband, proof, &self.keep)?
        } else {
            registry_args(self.args.codes.as_deref().unwrap_or_default())?;
            false
        };
        if fresh_generation {
            return Ok(RetirementPlan::Execute);
        }
        let review_codes = self.args.codes.as_ref().map(|codes| {
            codes
                .iter()
                .filter(|code| !self.keep.contains(code))
                .cloned()
                .collect::<Vec<_>>()
        });
        guard_wristband(tx, wristband)?;
        let review_scope = retirement_scope(tx, wristband)?;
        tx.execute(
            "UPDATE system.studio_retirements SET review_opened_at = clock_timestamp(),
               review_scope = $4,
               replay_projects = ARRAY(
                 SELECT project_id FROM studio.wristbands WHERE id = $2
                 UNION SELECT project_id FROM studio.issued_codes WHERE wristband_id = $2
                   AND ($3::text[] IS NULL OR code = ANY($3))
                 ORDER BY project_id
               ),
               review_generation = (
                 SELECT coalesce(jsonb_agg(jsonb_build_object('id', audit_ref, 'version', xmin::text,
                                           'project', project_id) ORDER BY audit_ref), '[]'::jsonb)
                 FROM studio.issued_codes WHERE wristband_id = $2 AND status = 'active'
                   AND ($3::text[] IS NULL OR code = ANY($3::text[]))
               )
             WHERE id = $1::text::uuid AND review_opened_at IS NULL",
            &[&reference, wristband, &review_codes, &review_scope],
        )?;
        Ok(RetirementPlan::Review(reference))
    }

    pub(super) fn resolve(
        &self,
        tx: &Tx<'_>,
        user: &str,
        projects: &[String],
    ) -> Result<(), CommandError> {
        tx.execute(
            "UPDATE system.studio_retirements SET resolved_at = clock_timestamp(), replay_projects = $4
             WHERE user_id = $1 AND operation_id = $2::text::uuid AND wristband_id = $3 AND resolved_at IS NULL",
            &[&user, &self.operation, &self.args.wristband_id, &projects],
        )?;
        Ok(())
    }
}

pub(super) fn retirement_proof(
    tx: &Tx<'_>,
    actor: &Actor,
    args: &CodesRetireArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let generations = retirement_generations(tx, actor, args, clock)?;
    let digests = generations.digests.concat();
    let signature = generations.sign(tx, actor, &args.wristband_id, &digests)?;
    Ok(format!("{signature}:{digests}"))
}

struct RetirementGenerations {
    scope: String,
    codes: Vec<String>,
    digests: Vec<String>,
}

const GENERATION_SIZE: usize = 64;

impl RetirementGenerations {
    fn sign(
        &self,
        tx: &Tx<'_>,
        actor: &Actor,
        wristband: &str,
        digests: &str,
    ) -> Result<String, CommandError> {
        let material =
            serde_json::json!([actor.user_id, wristband, self.scope, self.codes, digests]);
        Ok(hex::encode(super::http::rpc_fingerprint(
            tx,
            "studio_retirement_generations_at_enqueue",
            &material,
        )?))
    }

    fn matches(
        &self,
        tx: &Tx<'_>,
        actor: &Actor,
        wristband: &str,
        proof: &str,
        keep: &[String],
    ) -> Result<bool, CommandError> {
        let Some((signature, digests)) = proof.split_once(':') else {
            return Ok(false);
        };
        if digests.len() != self.codes.len() * GENERATION_SIZE
            || !digests.bytes().all(|byte| byte.is_ascii_hexdigit())
            || self.sign(tx, actor, wristband, digests)? != signature
        {
            return Ok(false);
        }
        let keep: std::collections::HashSet<_> = keep.iter().collect();
        Ok(self
            .codes
            .iter()
            .zip(&self.digests)
            .zip(digests.as_bytes().as_chunks::<GENERATION_SIZE>().0)
            .all(|((code, current), original)| {
                keep.contains(code) || current.as_bytes() == original
            }))
    }
}

fn retirement_generations(
    tx: &Tx<'_>,
    actor: &Actor,
    args: &CodesRetireArgs,
    clock: &dyn Clock,
) -> Result<RetirementGenerations, CommandError> {
    use sha2::{Digest, Sha256};

    let mut codes = args
        .codes
        .clone()
        .ok_or_else(super::http::invalid_arguments)?;
    registry_args(&codes)?;
    codes.sort_unstable();
    codes.dedup();
    let projects = registry_projects(tx, &args.wristband_id, &codes)?;
    let audit = audit(Some(actor), clock)?;
    guard_retirement_scope(tx, &StudioDirectory::new(tx, &audit), actor, &projects)?;
    guard_wristband(tx, &args.wristband_id)?;
    if locked_wristband_project(tx, &args.wristband_id)?
        .is_some_and(|project| !projects.contains(&project))
    {
        return Err(retirement_scope_changed());
    }
    let rows = tx.query(
        "SELECT code, project_id, audit_ref::text, xmin::text FROM studio.issued_codes
         WHERE wristband_id = $1 AND code = ANY($2) ORDER BY code FOR UPDATE",
        &[&args.wristband_id, &codes],
    )?;
    let mut generations = std::collections::BTreeMap::new();
    for row in rows {
        let project: &str = row.try_get(1)?;
        if !projects.iter().any(|known| known == project) {
            return Err(retirement_scope_changed());
        }
        let code: String = row.try_get(0)?;
        let reference: &str = row.try_get(2)?;
        let version: &str = row.try_get(3)?;
        let material = serde_json::json!([project, reference, version]);
        generations.insert(code, hex::encode(Sha256::digest(material.to_string())));
    }
    let digests = codes
        .iter()
        .map(|code| {
            generations
                .remove(code)
                .unwrap_or_else(|| "0".repeat(GENERATION_SIZE))
        })
        .collect();
    Ok(RetirementGenerations {
        scope: retirement_scope(tx, &args.wristband_id)?,
        codes,
        digests,
    })
}

/// Includes the most recent deletion when there is no live row. Call while
/// holding the wristband guard so a concurrent insert cannot change scope.
pub(crate) fn retirement_scope(tx: &Tx<'_>, wristband: &str) -> Result<String, CommandError> {
    Ok(tx
        .query_one(
            "SELECT concat(
                coalesce((SELECT generation FROM audit.target_generations WHERE target_type = 'studio.wristbands'), 0),
                ':', coalesce(
                    (SELECT retirement_scope FROM studio.wristbands WHERE id = $1),
                    (SELECT scope FROM studio.retirement_scope_tombstones WHERE wristband_id = $1)
                )::text
            )",
            &[&wristband],
        )?
        .try_get(0)?)
}

pub(super) fn rollback_retirements(
    tx: &Tx<'_>,
    actor: &Actor,
    wristband: &str,
    project: &str,
    codes: &[String],
    clock: &dyn Clock,
) -> Result<Vec<serde_json::Value>, CommandError> {
    codes.chunks(1_000).map(|codes| {
        let proof = retirement_proof(tx, actor, &CodesRetireArgs {
            wristband_id: wristband.into(),
            codes: Some(codes.to_vec()),
        }, clock)?;
        Ok(serde_json::json!({
            "wristbandId": wristband, "projectId": project, "codes": codes, "generationProof": proof
        }))
    }).collect()
}

fn proven_deleted_codes(
    id: &str,
    tx: &Tx<'_>,
    actor: &Actor,
    clock: &dyn Clock,
    receipt: Option<&DeleteReceipt>,
) -> Result<Option<Vec<String>>, CommandError> {
    let device = actor.device_id.as_deref().unwrap_or_default();
    let audit = audit(Some(actor), clock)?;
    let directory = StudioDirectory::new(tx, &audit);
    let root = receipt.map(|receipt| receipt.root.as_str());
    let projects = lock_retirement_scope(tx, &directory, actor, id, None, root)?;
    let authority = tx.query_opt(
        "SELECT project_id, generations, retirement_scope FROM system.studio_retirement_authority
         WHERE wristband_id = $1 AND user_id = $2 AND device_id = $3
           AND delete_root IS NOT DISTINCT FROM $4::text::uuid",
        &[&id, &actor.user_id, &device, &root],
    )?;
    if let Some(authority) = &authority {
        let project: &str = authority.try_get(0)?;
        if !projects.iter().any(|known| known == project) {
            return Err(retirement_scope_changed());
        }
    }
    let rows = tx.query(
        "SELECT code, project_id, audit_ref::text, xmin::text FROM studio.issued_codes
         WHERE wristband_id = $1 AND status = 'active' ORDER BY code FOR UPDATE",
        &[&id],
    )?;
    if rows.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let Some(authority) = authority else {
        return Ok(None);
    };
    let project: &str = authority.try_get(0)?;
    if receipt.is_some_and(|receipt| project != receipt.project) {
        return Ok(None);
    }
    if authority.try_get::<_, &str>(2)? != retirement_scope(tx, id)? {
        return Ok(None);
    }
    if tx
        .query_opt("SELECT id FROM studio.wristbands WHERE id = $1", &[&id])?
        .is_some()
    {
        return Ok(None);
    }
    let generations: serde_json::Value = authority.try_get(1)?;
    let mut codes = Vec::with_capacity(rows.len());
    for row in rows {
        let id: &str = row.try_get(2)?;
        let version: &str = row.try_get(3)?;
        if row.try_get::<_, &str>(1)? != project || generations[id].as_str() != Some(version) {
            return Ok(None);
        }
        codes.push(row.try_get(0)?);
    }
    Ok(Some(codes))
}

pub(super) fn codes_reserve_range(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesReserveRangeArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    codes_reserve_range_with_projects(actor, tx, args, clock).map(drop)
}

pub(super) fn codes_reserve_range_with_projects(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesReserveRangeArgs,
    clock: &dyn Clock,
) -> Result<Vec<String>, CommandError> {
    let audit = audit(actor, clock)?;
    if args.codes.is_empty()
        || args.codes.len() > 100_000
        || args.codes.iter().any(|code| {
            code.is_empty() || code.len() > 14 || !code.is_ascii() || code.contains('\0')
        })
    {
        return Err(CommandError::validation(
            "codes",
            kemxtri_kernel::message::Message::new("error.rpc.invalidArguments"),
        ));
    }
    let directory = StudioDirectory::new(tx, &audit);
    let projects = guard_registration(
        tx,
        &directory,
        actor.ok_or_else(CommandError::signed_out)?,
        &args.wristband_id,
        &args.project_id,
        &args.codes,
    )?;
    let taken = directory.register_codes(
        &args.wristband_id,
        &args.project_id,
        "manual",
        &args.codes,
        clock.now_unix_ms(),
    )?;
    if !taken.is_empty() {
        // The RPC transaction rolls back the entire range.
        return Err(CommandError::conflict(
            "codes",
            kemxtri_kernel::message::Message::new("error.dataset.numberRangeTaken"),
        ));
    }
    Ok(projects)
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct CodeMatchDto {
    pub code: String,
    pub wristband_id: String,
    pub project_id: String,
    pub wristband_name: Option<String>,
    pub project_name: Option<String>,
    pub source: String,
    pub status: String,
    pub issued_at_ms: f64,
    pub retired_at_ms: Option<f64>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct CodeSearchDto {
    pub matches: Vec<CodeMatchDto>,
    /// More codes matched than are shown.
    pub more: bool,
}

pub(super) fn codes_search(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesSearchArgs,
    clock: &dyn Clock,
) -> Result<CodeSearchDto, CommandError> {
    let audit = audit(actor, clock)?;
    let needle = args.needle.trim().to_uppercase();
    let limit = i64::from(args.limit.clamp(1, 200));
    if needle.is_empty() {
        return Ok(CodeSearchDto {
            matches: Vec::new(),
            more: false,
        });
    }
    let directory = StudioDirectory::new(tx, &audit);
    let mut rows = directory.search_codes(&needle, limit + 1)?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let mut matches = Vec::with_capacity(rows.len());
    for row in rows {
        let wristband = directory.wristband(&row.wristband_id)?;
        let project = directory.project(&row.project_id)?;
        matches.push(CodeMatchDto {
            wristband_name: wristband.map(|wristband| wristband.name),
            project_name: project.map(|project| project.name),
            code: row.code,
            wristband_id: row.wristband_id,
            project_id: row.project_id,
            source: row.source,
            status: row.status,
            issued_at_ms: row.issued_at_ms as f64,
            retired_at_ms: row.retired_at_ms.map(|ms| ms as f64),
        });
    }
    Ok(CodeSearchDto { matches, more })
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct CodeCountsDto {
    pub active: u32,
    pub retired: u32,
}

pub(super) fn codes_counts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: CodesCountsArgs,
    clock: &dyn Clock,
) -> Result<CodeCountsDto, CommandError> {
    let audit = audit(actor, clock)?;
    let (active, retired) = StudioDirectory::new(tx, &audit).code_counts()?;
    Ok(CodeCountsDto {
        active: active.try_into().unwrap_or(u32::MAX),
        retired: retired.try_into().unwrap_or(u32::MAX),
    })
}
