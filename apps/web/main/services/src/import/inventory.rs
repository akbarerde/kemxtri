use kemxtri_kernel::clock::SystemClock;
use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{
    ImportCount, ImportError,
    copy::{Kind::*, Table, col, copy_table},
};
use crate::services::stock;

// The migration creates the Material category; the rest must be empty.
pub(super) const TABLES: &[(&str, &str)] = &[
    ("inventory.categories", "category_key <> 'material'"),
    ("inventory.items", "TRUE"),
    ("inventory.stock_movements", "TRUE"),
    ("inventory.reservations", "TRUE"),
    ("inventory.opnames", "TRUE"),
    ("inventory.opname_lines", "TRUE"),
];

pub(super) fn import_inventory(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
) -> Result<ImportCount, ImportError> {
    let categories = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "inventory_categories",
            "inventory.categories",
            &[
                col("category_key", Text),
                col("name", Text),
                col("description", Text),
                col("uom", Text),
                col("parent_key", Text),
            ],
            // Parents before their subcategories.
            "parent_key IS NOT NULL, category_key",
        )
        .with_conflict(
            "ON CONFLICT (category_key) DO UPDATE SET name = EXCLUDED.name,
        description = EXCLUDED.description, uom = EXCLUDED.uom,
        parent_key = EXCLUDED.parent_key, changed_by = EXCLUDED.changed_by,
        changed_at_ms = EXCLUDED.changed_at_ms",
        ),
    )?;

    let items = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "inventory_items",
            "inventory.items",
            &[
                col("id", Text),
                col("name", Text),
                col("name_key", Text),
                col("category", Text),
                col("category_key", Text),
                col("created_at_ms", Int),
                col("updated_at_ms", Int),
                col("uom", Text),
                col("specifications", Text),
                col("code", Text),
                col("code_key", Text),
                col("min_stock_milli", Int),
            ],
            "created_at_ms, id",
        ),
    )?;

    let movements = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "inventory_stock_movements",
            "inventory.stock_movements",
            &[
                col("id", Int),
                col("item_id", Text),
                col("item_code", Text),
                col("item_name", Text),
                col("item_category", Text),
                col("kind", Text),
                col("qty_milli", Int),
                col("balance_after_milli", Int),
                col("unit_cost_sen", Int),
                col("value_sen", Int),
                col("value_after_sen", Int),
                col("reference", Text),
                col("ref_kind", Text),
                col("ref_id", Text),
                col("note", Text),
                col("recorded_at_ms", Int),
            ],
            "id",
        )
        .with_identity(),
    )?;

    let opnames = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "inventory_opnames",
            "inventory.opnames",
            &[
                col("id", Text),
                col("number", Text),
                col("status", Text),
                col("note", Text),
                col("created_at_ms", Int),
                col("posted_at_ms", Int),
            ],
            "created_at_ms, id",
        ),
    )?;
    let opname_lines = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "inventory_opname_lines",
            "inventory.opname_lines",
            &[
                col("opname_id", Text),
                col("item_id", Text),
                col("counted_milli", Int),
                col("system_milli", Int),
                col("item_code", Text),
                col("item_name", Text),
                col("item_category", Text),
                col("uom", Text),
            ],
            "opname_id, item_id",
        ),
    )?;

    // Reservations follow the wristbands, so they are rebuilt from the
    // studio directory instead of being copied.
    stock::rebuild_reservations(tx, &SystemClock, audit)
        .map_err(|error| ImportError::Refused(error.to_string()))?;
    let reservations: i64 = tx
        .query_one("SELECT COUNT(*) FROM inventory.reservations", &[])?
        .try_get(0)?;
    Ok(ImportCount {
        module: "inventory",
        tables: vec![
            ("categories", categories),
            ("items", items),
            ("stock_movements", movements),
            ("opnames", opnames),
            ("opname_lines", opname_lines),
            ("reservations (rebuilt)", reservations as u64),
        ],
        skipped: Vec::new(),
    })
}
