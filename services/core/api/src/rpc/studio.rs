//! The studio directory as the ERP screens read it: the projects and
//! wristbands Sales links to.

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use kemxtri_studio_directory::{ProjectRow, StudioDirectory};
use serde::Serialize;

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
    let audit = audit(actor, clock)?;
    studio_projects::guard_facts(
        tx,
        &StudioDirectory::new(tx, &audit),
        actor.ok_or_else(CommandError::signed_out)?,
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

pub(super) fn studio_wristband_facts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioWristbandFactsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    studio_projects::guard_facts(
        tx,
        &StudioDirectory::new(tx, &audit),
        actor.ok_or_else(CommandError::signed_out)?,
        &args.project_id,
        false,
    )?;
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
    )
}

pub(super) fn studio_delete_facts(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: StudioDeleteFactsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    let directory = StudioDirectory::new(tx, &audit);
    if let Some(id) = args.wristband_id.as_deref()
        && let Some(wristband) = directory.wristband(id)?
    {
        studio_projects::guard_facts(tx, &directory, actor, &wristband.project_id, false)?;
    }
    if let Some(id) = args.project_id.as_deref() {
        studio_projects::guard_facts(tx, &directory, actor, id, true)?;
    }
    production::delete_facts(
        tx,
        clock,
        &audit,
        args.wristband_id.as_deref(),
        args.project_id.as_deref(),
    )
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
    let audit = audit(actor, clock)?;
    if !matches!(args.source.as_str(), "generated" | "imported" | "manual") {
        return Err(CommandError::validation(
            "source",
            kemxtri_kernel::message::Message::new("error.rpc.invalidArguments"),
        ));
    }
    registry_args(&args.codes)?;
    let directory = StudioDirectory::new(tx, &audit);
    studio_projects::guard_code_registration(
        &directory,
        actor.ok_or_else(CommandError::signed_out)?,
        &args.project_id,
    )?;
    let taken = directory.register_codes(
        &args.wristband_id,
        &args.project_id,
        &args.source,
        &args.codes,
        clock.now_unix_ms(),
    )?;
    Ok(CodesTakenDto { taken })
}

pub(super) fn codes_retire(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesRetireArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    if let Some(codes) = &args.codes {
        registry_args(codes)?;
    }
    StudioDirectory::new(tx, &audit).retire_codes(
        &args.wristband_id,
        args.codes.as_deref(),
        clock.now_unix_ms(),
    )?;
    Ok(())
}

pub(super) fn codes_reserve_range(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CodesReserveRangeArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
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
    studio_projects::guard_code_registration(
        &directory,
        actor.ok_or_else(CommandError::signed_out)?,
        &args.project_id,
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
    Ok(())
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
