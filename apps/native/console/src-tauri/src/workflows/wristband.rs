//! Wristband settings that span modules: the codes follow the quantity,
//! numbers must still fit it, and a locked (exported) wristband keeps its
//! print settings.

use kemxtri_dataset::{Datasets, DatasetsError};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};

use crate::error::CommandError;
use crate::state::AppState;

/// Saves the wristband's settings, in one transaction:
///
/// - while locked, the security cut and add-ons can't change and the
///   quantity can only grow;
/// - a new quantity resizes generated codes (imported or typed codes set
///   the quantity themselves, so a different one is refused);
/// - with numbers on, the last number must still fit the number format.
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
    if datasets.is_locked(id)? {
        let locked = |what| CommandError::from(DatasetsError::Locked { what });
        if input.security_cut != current.security_cut {
            return Err(locked("security cut"));
        }
        if input.qr_code != current.qr_code || input.sequential_number != current.sequential_number
        {
            return Err(locked("add-ons"));
        }
        if input.quantity < current.quantity {
            return Err(locked("quantity"));
        }
    }
    if input.quantity != current.quantity {
        datasets.resize(id, &current.project_id, input.quantity)?;
    }
    if input.sequential_number && (input.quantity != current.quantity || !current.sequential_number)
    {
        datasets.check_number_width(id, &input.category, input.quantity)?;
    }
    let updated = projects.update_wristband(id, input)?;
    tx.commit()?;
    Ok(updated)
}
