//! Material reservations live on the server, which keeps them from the
//! wristband facts Studio sends (see `server_link`). These functions keep the
//! call sites of the old in-process workflow: each queues the facts for
//! sending: the facts are written to the outbox in the same transaction as the
//! local change, and the sync loop sends them in order.

use rusqlite::Connection;

use crate::error::CommandError;
use crate::server_link;

/// The wristband's material, quantity or printed output changed.
pub(crate) fn sync_reservation(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    server_link::sync_wristband(conn, wristband_id)
}

/// The wristband was deleted or replaced: the server frees its sheets.
pub(crate) fn release_reservation(
    conn: &Connection,
    wristband_id: &str,
) -> Result<(), CommandError> {
    server_link::delete_wristband(conn, wristband_id)
}
