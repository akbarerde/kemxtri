use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{
    ImportCount, ImportError,
    copy::{Kind::*, Table, col, copy_table},
};

pub(super) const TABLES: &[(&str, &str)] = &[("organizer.price_tables", "TRUE")];

/// The price tables only: the old settings (a device token) and the outbox
/// belong to the Console sync that stage 5 retires, so they are not copied.
pub(super) fn import_organizer(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
) -> Result<ImportCount, ImportError> {
    let tables = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "portal_price_tables",
            "organizer.price_tables",
            &[
                col("version", Int),
                col("json", Json),
                col("state", Text),
                col("saved_at_ms", Int),
            ],
            "version",
        ),
    )?;
    Ok(ImportCount {
        module: "organizer",
        tables: vec![("price_tables", tables)],
        skipped: Vec::new(),
    })
}
