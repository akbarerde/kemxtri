//! The studio directory as the ERP screens read it: the projects and
//! wristbands Sales links to.

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use kemxtri_studio_directory::StudioDirectory;
use serde::Serialize;

use super::{Actor, ListStudioProjectsArgs, ListStudioWristbandsArgs};
use crate::services::audit;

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
