//! The studio directory as the ERP screens read it: the projects and
//! wristbands Sales links to.

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use kemxtri_studio_directory::{ProjectRow, StudioDirectory};
use serde::Serialize;

use super::{
    Actor, ListStudioProjectsArgs, ListStudioWristbandsArgs, ProductionEventArgs,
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
