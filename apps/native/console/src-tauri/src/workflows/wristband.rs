//! Wristband settings that span modules: created data follows the
//! quantity, imported data sets it, and a locked (exported) wristband keeps
//! its print settings.

use kemxtri_dataset::{Datasets, DatasetsError, Locked};
use kemxtri_export::Exports;
use kemxtri_inventory::Inventory;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};
use rusqlite::Connection;

use crate::error::CommandError;
use crate::state::AppState;

pub fn create(
    state: &AppState,
    project_id: &str,
    input: WristbandInput,
) -> Result<WristbandDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let wristband = Projects::new(&conn, &SystemClock).add_wristband(project_id, input)?;
    sync_stock(&tx, None, &wristband)?;
    tx.commit()?;
    Ok(wristband)
}

/// Moves stock with the wristband's material and quantity, inside the
/// transaction that saves the wristband.
pub(super) fn sync_stock(
    conn: &Connection,
    before: Option<&WristbandDto>,
    after: &WristbandDto,
) -> Result<(), CommandError> {
    Inventory::new(conn, &SystemClock).sync_wristband_stock(
        &after.id,
        before.map(|wristband| (wristband.material.as_str(), wristband.quantity)),
        (&after.material, after.quantity),
        &stock_note(&after.name),
    )?;
    Ok(())
}

/// Ends the stock allocation of a wristband that is being deleted or
/// replaced by a project import: what its last Generate didn't print goes
/// back to stock. Runs in the caller's transaction, before the wristband's
/// export runs are removed (they say what was printed).
pub(super) fn release_stock(
    conn: &Connection,
    id: &str,
    name: &str,
    quantity: u32,
) -> Result<(), CommandError> {
    let printed = Exports::new(conn, &SystemClock)
        .last_printed(id)?
        .map_or(0, |run| run.last_row);
    Inventory::new(conn, &SystemClock).release_wristband_stock(
        id,
        quantity,
        printed,
        &stock_note(name),
    )?;
    Ok(())
}

/// The note of the stock movements a wristband makes.
fn stock_note(name: &str) -> String {
    format!("Wristband · {name}")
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
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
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
    }
    sync_stock(&tx, Some(&current), &updated)?;
    tx.commit()?;
    Ok(updated)
}
