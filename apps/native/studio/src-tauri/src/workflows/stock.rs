//! Material reservations live on the server, which keeps them from the
//! wristband facts Studio sends (see `server_link`). These functions keep the
//! call sites of the old in-process workflow: each queues the facts for
//! sending, and the link's thread sends them once the local change is saved.

use rusqlite::Connection;

use crate::error::CommandError;
use crate::server_link;

/// The wristband's material, quantity or printed output changed.
pub(crate) fn sync_reservation(_conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    server_link::sync_wristband(wristband_id);
    Ok(())
}

/// The wristband was deleted or replaced: the server frees its sheets.
pub(crate) fn release_reservation(
    _conn: &Connection,
    wristband_id: &str,
) -> Result<(), CommandError> {
    server_link::delete_wristband(wristband_id);
    Ok(())
}

/// Everything may have changed (a restore brought data back): send it all.
pub fn rebuild_reservations(_conn: &Connection) -> Result<usize, CommandError> {
    server_link::sync_everything();
    Ok(0)
}
