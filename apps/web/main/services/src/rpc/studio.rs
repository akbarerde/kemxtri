//! The studio directory as the ERP screens read it: the projects and
//! wristbands Sales links to.

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use kemxtri_studio_directory::{ProjectRow, StudioDirectory};
use serde::Serialize;

use super::{
    Actor, ListStudioProjectsArgs, ListStudioWristbandsArgs, ProductionReturnArgs,
    ProductionTakeArgs, StudioDeleteFactsArgs, StudioProjectFactsArgs, StudioWristbandFactsArgs,
};
use crate::services::{
    audit,
    production::{self, WristbandFacts},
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
