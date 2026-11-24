//! Wristband settings that span modules: created data follows the
//! quantity, imported data sets it, and a locked (exported) wristband keeps
//! its print settings.

use kemxtri_dataset::{Datasets, DatasetsError};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};

use crate::error::CommandError;
use crate::state::AppState;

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
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
    let current = projects.get_wristband(id)?;
    if datasets.is_locked(id)? && input.security_cut != current.security_cut {
        return Err(DatasetsError::Locked {
            what: "security cut",
        }
        .into());
    }
    // Saved first, so the projects module checks the quantity's range
    // before the data grows; the transaction undoes it if resizing fails.
    let updated = projects.update_wristband(id, input)?;
    if updated.quantity != current.quantity {
        datasets.resize(id, &current.project_id, updated.quantity)?;
    }
    tx.commit()?;
    Ok(updated)
}
