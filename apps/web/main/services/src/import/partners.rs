use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{
    ImportCount, ImportError,
    copy::{Kind::*, Table, col, copy_table},
};

pub(super) const TABLES: &[(&str, &str)] = &[("partners.partners", "TRUE")];

pub(super) fn import_partners(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
) -> Result<ImportCount, ImportError> {
    let rows = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "partners_partners",
            "partners.partners",
            &[
                col("id", Text),
                col("kind", Text),
                col("code", Text),
                col("code_key", Text),
                col("name", Text),
                col("name_key", Text),
                col("contact_person", Text),
                col("phone", Text),
                col("email", Text),
                col("address", Text),
                col("city", Text),
                col("tax_id", Text),
                col("payment_terms_days", Int),
                col("notes", Text),
                col("active", Bool),
                col("created_at_ms", Int),
                col("updated_at_ms", Int),
            ],
            "created_at_ms, id",
        ),
    )?;
    Ok(ImportCount {
        module: "partners",
        tables: vec![("partners", rows)],
        skipped: Vec::new(),
    })
}
