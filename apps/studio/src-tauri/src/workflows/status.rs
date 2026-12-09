//! A wristband's status, derived from the other modules: Exported while it
//! has an export lock; otherwise Ready to export once it has artwork, data and
//! a saved layout with at least one element; otherwise In progress.

use std::path::Path;

use kemxtri_artwork::Artworks;
use kemxtri_dataset::Datasets;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::Layouts;
use kemxtri_projects::{Projects, WristbandStatusDto};
use rusqlite::Connection;

use crate::error::CommandError;

/// Recomputes and stores the status of `wristband_id`. Call it after any
/// change to the artwork, the data, the layout or the lock.
pub fn sync(conn: &Connection, assets_dir: &Path, wristband_id: &str) -> Result<(), CommandError> {
    let datasets = Datasets::new(conn, &SystemClock);
    let status = if datasets.is_export_locked(wristband_id)? {
        WristbandStatusDto::Exported
    } else {
        let ready = Artworks::new(conn, &SystemClock, assets_dir)
            .get(wristband_id)?
            .is_some()
            && datasets.data(wristband_id)?.source.is_some()
            && !Layouts::new(conn, &SystemClock)
                .get(wristband_id)?
                .elements
                .is_empty();
        if ready {
            WristbandStatusDto::ReadyToExport
        } else {
            WristbandStatusDto::InProgress
        }
    };
    Ok(Projects::new(conn, &SystemClock).set_status(wristband_id, status)?)
}
