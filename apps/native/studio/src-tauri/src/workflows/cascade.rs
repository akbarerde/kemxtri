//! Deletes that span modules. Modules never reference each other, so the
//! composition root removes a wristband's artwork, data (its codes are
//! retired, never issued again), canvas and export runs when the wristband
//! goes, and returns the material it hasn't printed, in one transaction.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use kemxtri_artwork::Artworks;
use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::Layouts;
use kemxtri_projects::Projects;
use rusqlite::Connection;

use crate::error::CommandError;
use crate::server_link::{self, Link};
use crate::state::AppState;

/// Deletes the wristband with its artwork row, data, canvas and export
/// runs; the sheets it reserved are free again.
pub fn delete_wristband(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let wristband = projects.get_wristband(id)?;
    server_link::guard_publications(&conn, Some(id), &wristband.project_id)?;
    crate::sync::projects::edit_wristband(&conn, id)?;
    let link = Link::open(state).ok();
    let delete_root =
        server_link::queue_paired_delete(&conn, id, &wristband.project_id, link.as_ref())?;
    projects.delete_wristband(id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir).remove(id)?;
    Datasets::new(&conn, &SystemClock).remove(id)?;
    super::codes::delete(&conn, id, &wristband.project_id, &delete_root)?;
    Layouts::new(&conn, &SystemClock).remove(id)?;
    Exports::new(&conn, &SystemClock).remove_wristband(id)?;
    tx.commit()?;
    Ok(())
}

/// Deletes the project with its wristbands, as [`delete_wristband`] does
/// for each.
pub fn delete_project(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    projects.get_project(id)?;
    server_link::guard_publications(&conn, None, id)?;
    crate::sync::projects::edit(&conn, id)?;
    let wristbands = projects.list_wristbands(Some(id))?;
    let link = Link::open(state).ok();
    let delete_roots = wristbands
        .iter()
        .map(|wristband| {
            let root = server_link::queue_paired_delete(&conn, &wristband.id, id, link.as_ref())?;
            Ok::<_, CommandError>((wristband.id.clone(), root))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    projects.delete_project(id)?;
    let artworks = Artworks::new(&conn, &SystemClock, &state.assets_dir);
    let datasets = Datasets::new(&conn, &SystemClock);
    let layouts = Layouts::new(&conn, &SystemClock);
    for wristband in &wristbands {
        artworks.remove(&wristband.id)?;
        datasets.remove(&wristband.id)?;
        super::codes::delete(&conn, &wristband.id, id, &delete_roots[&wristband.id])?;
        layouts.remove(&wristband.id)?;
    }
    Exports::new(&conn, &SystemClock).remove_project(id)?;
    server_link::queue_project_delete(&conn, id, delete_roots, link.as_ref())?;
    crate::sync::projects::forget(&conn, id)?;
    tx.commit()?;
    Ok(())
}

/// Removes the export runs of wristbands that no longer exist: deletes
/// made before runs went with their wristband left them, and restoring an
/// older backup brings them back. Returns how many wristbands had runs.
pub fn remove_orphan_runs(conn: &Connection) -> Result<usize, CommandError> {
    let tx = conn.unchecked_transaction()?;
    let live: HashSet<String> = Projects::new(conn, &SystemClock)
        .list_wristbands(None)?
        .into_iter()
        .map(|wristband| wristband.id)
        .collect();
    let exports = Exports::new(conn, &SystemClock);
    let orphans: BTreeSet<String> = exports
        .all_runs()?
        .into_iter()
        .map(|run| run.wristband_id)
        .filter(|id| !live.contains(id))
        .collect();
    for id in &orphans {
        exports.remove_wristband(id)?;
    }
    tx.commit()?;
    Ok(orphans.len())
}
