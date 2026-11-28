//! Deletes that span modules. Modules never reference each other, so the
//! composition root removes a wristband's artwork and data (its codes are
//! retired, never issued again) when the wristband goes, in one
//! transaction.

use kemxtri_artwork::Artworks;
use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_inventory::Inventory;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::Layouts;
use kemxtri_projects::Projects;

use crate::error::CommandError;
use crate::state::AppState;

/// Deletes the wristband, its artwork row and its data.
pub fn delete_wristband(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    Projects::new(&conn, &SystemClock).delete_wristband(id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir).remove(id)?;
    Datasets::new(&conn, &SystemClock).remove(id)?;
    Layouts::new(&conn, &SystemClock).remove(id)?;
    Exports::new(&conn, &SystemClock).remove_wristband(id)?;
    Inventory::new(&conn, &SystemClock).forget_wristband_stock(id)?;
    tx.commit()?;
    Ok(())
}

/// Deletes the project with its wristbands, their artwork rows and data.
pub fn delete_project(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let wristbands = projects.list_wristbands(Some(id))?;
    projects.delete_project(id)?;
    let artworks = Artworks::new(&conn, &SystemClock, &state.assets_dir);
    let datasets = Datasets::new(&conn, &SystemClock);
    let layouts = Layouts::new(&conn, &SystemClock);
    let inventory = Inventory::new(&conn, &SystemClock);
    for wristband in wristbands {
        artworks.remove(&wristband.id)?;
        datasets.remove(&wristband.id)?;
        layouts.remove(&wristband.id)?;
        inventory.forget_wristband_stock(&wristband.id)?;
    }
    Exports::new(&conn, &SystemClock).remove_project(id)?;
    tx.commit()?;
    Ok(())
}
