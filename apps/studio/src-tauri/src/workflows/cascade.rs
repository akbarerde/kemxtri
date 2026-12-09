//! Deletes that span modules. Modules never reference each other, so the
//! composition root removes a wristband's artwork, data (its codes are
//! retired, never issued again), canvas and export runs when the wristband
//! goes, and returns the material it hasn't printed, in one transaction.

use std::collections::{BTreeSet, HashSet};

use kemxtri_artwork::Artworks;
use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::Layouts;
use kemxtri_projects::Projects;
use rusqlite::Connection;

use crate::error::CommandError;
use crate::state::AppState;

/// Deletes the wristband with its artwork row, data, canvas and export
/// runs; the sheets it reserved are free again.
pub fn delete_wristband(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    projects.get_wristband(id)?;
    projects.delete_wristband(id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir).remove(id)?;
    Datasets::new(&conn, &SystemClock).remove(id)?;
    super::codes::delete(&conn, id)?;
    Layouts::new(&conn, &SystemClock).remove(id)?;
    Exports::new(&conn, &SystemClock).remove_wristband(id)?;
    remove_publications(&conn, &[id.to_owned()], None)?;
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
    let wristbands = projects.list_wristbands(Some(id))?;
    projects.delete_project(id)?;
    let artworks = Artworks::new(&conn, &SystemClock, &state.assets_dir);
    let datasets = Datasets::new(&conn, &SystemClock);
    let layouts = Layouts::new(&conn, &SystemClock);
    for wristband in &wristbands {
        artworks.remove(&wristband.id)?;
        datasets.remove(&wristband.id)?;
        super::codes::delete(&conn, &wristband.id)?;
        layouts.remove(&wristband.id)?;
    }
    Exports::new(&conn, &SystemClock).remove_project(id)?;
    let ids: Vec<String> = wristbands.iter().map(|w| w.id.clone()).collect();
    remove_publications(&conn, &ids, Some(id))?;
    tx.commit()?;
    Ok(())
}

/// Deletes staged-publication rows (and their `.part` files) for the given
/// wristbands/project: after deletion, startup recovery can never finish
/// them (validation needs the live run), so without this they would be
/// retained, re-logged, and carried into backups indefinitely.
fn remove_publications(
    conn: &Connection,
    wristband_ids: &[String],
    project_id: Option<&str>,
) -> Result<(), CommandError> {
    let rows: Vec<(String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT key, value FROM system_settings \
                 WHERE key LIKE 'studio.runPublication:%'",
            )
            .map_err(CommandError::from)?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(CommandError::from)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(CommandError::from)?
    };
    for (key, value) in rows {
        let Ok(publication) = serde_json::from_str::<serde_json::Value>(&value) else {
            continue;
        };
        let belongs = publication
            .get("wristband_id")
            .and_then(|v| v.as_str())
            .is_some_and(|id| wristband_ids.iter().any(|w| w == id))
            || (project_id.is_some()
                && publication
                    .get("project_id")
                    .and_then(|v| v.as_str())
                    .is_some_and(|id| Some(id) == project_id));
        if !belongs {
            continue;
        }
        conn.execute("DELETE FROM system_settings WHERE key = ?1", [key])
            .map_err(CommandError::from)?;
        for field in ["pdf", "data"] {
            if let Some(part) = publication
                .get(field)
                .and_then(|output| output.get("part"))
                .and_then(|part| part.as_str())
            {
                let _ = std::fs::remove_file(part);
            }
        }
    }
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
