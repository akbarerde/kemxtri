//! Deletes that span modules. Modules never reference each other, so the
//! composition root removes a wristband's artwork when the wristband goes.

use kemxtri_artwork::Artworks;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::Projects;

use crate::error::CommandError;
use crate::state::AppState;

/// Deletes the wristband, then its artwork row.
///
/// The projects delete runs first: if the artwork step then failed, a
/// harmless orphan row would remain, rather than a wristband that silently
/// lost its artwork.
pub fn delete_wristband(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    Projects::new(&conn, &SystemClock).delete_wristband(id)?;
    Artworks::new(&conn, &SystemClock, &state.assets_dir).remove(id)?;
    Ok(())
}

/// Deletes the project with its wristbands, then their artwork rows.
pub fn delete_project(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let projects = Projects::new(&conn, &SystemClock);
    let wristbands = projects.list_wristbands(Some(id))?;
    projects.delete_project(id)?;
    let artworks = Artworks::new(&conn, &SystemClock, &state.assets_dir);
    for wristband in wristbands {
        artworks.remove(&wristband.id)?;
    }
    Ok(())
}
