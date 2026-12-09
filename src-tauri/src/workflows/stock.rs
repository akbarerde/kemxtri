//! Material reservations used to live on the server. Studio is fully
//! local now, so there is nothing to reserve or report: this hook stays
//! as a no-op so its call sites (inside the same transaction as the local
//! change) keep their shape if a local reservation is ever needed again.

use rusqlite::Connection;

use crate::error::CommandError;

/// The wristband's material, quantity or printed output changed.
/// Offline: nothing is reserved or reported anywhere.
pub(crate) fn sync_reservation(
    _conn: &Connection,
    _wristband_id: &str,
) -> Result<(), CommandError> {
    Ok(())
}
