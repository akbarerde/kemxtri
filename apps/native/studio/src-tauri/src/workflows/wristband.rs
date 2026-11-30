//! Wristband settings that span modules: created data follows the
//! quantity, imported data sets it, and a locked (exported) wristband keeps
//! its print settings.

use kemxtri_dataset::{Datasets, DatasetsError, Locked};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};

use crate::error::CommandError;
use crate::server_link::ServerRegistry;
use crate::state::AppState;
use crate::workflows::stock;

pub fn create(
    state: &AppState,
    project_id: &str,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    crate::sync::projects::edit(&conn, project_id)?;
    let wristband = Projects::new(&conn, &SystemClock).add_wristband(project_id, input)?;
    stock::sync_reservation(&tx, &wristband.id)?;
    tx.commit()?;
    Ok(wristband)
}

/// Saves the wristband's details, in one transaction:
///
/// - while locked, the security cut can't change and the quantity can only
///   grow;
/// - a new quantity resizes created data (imported data sets the quantity
///   itself, so a different one is refused).
pub fn update(
    state: &AppState,
    id: &str,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    let conn = state.lock_db()?;
    // Before the transaction: dropped after it (see `ServerRegistry`).
    let registry = ServerRegistry::new(state, &conn);
    let tx = conn.unchecked_transaction()?;
    crate::sync::projects::edit_wristband(&conn, id)?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::with_registry(&conn, &SystemClock, &registry);
    let current = projects.get_wristband(id)?;
    if datasets.is_locked(id)? && input.security_cut != current.security_cut {
        return Err(DatasetsError::Locked {
            what: Locked::SecurityCut,
        }
        .into());
    }
    // Saved first, so the projects module checks the quantity's range
    // before the data grows; the transaction undoes it if resizing fails.
    let updated = projects.update_wristband(id, input)?;
    if current.material.to_lowercase() != updated.material.to_lowercase()
        && datasets.is_export_locked(id)?
    {
        return Err(DatasetsError::Locked {
            what: Locked::Material,
        }
        .into());
    }
    if updated.quantity != current.quantity {
        datasets.resize(id, &current.project_id, updated.quantity)?;
        super::codes::note_entered(&conn, id)?;
    }
    stock::sync_reservation(&tx, id)?;
    tx.commit()?;
    registry.committed();
    Ok(updated)
}
