//! SQLite storage for items, stock movements and reservations.

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::domain::{
    Item, ItemCategory, ItemCode, ItemId, ItemName, Money, MovementKind, Qty, StockMovement,
};

// The newest movement is the source of truth for on hand and value;
// reservations are summed per item.
const COLUMNS: &str = "id, name, category, created_at_ms, updated_at_ms, uom, specifications,
    code, min_stock_milli,
    COALESCE((SELECT balance_after_milli FROM inventory_stock_movements
              WHERE item_id = inventory_items.id ORDER BY id DESC LIMIT 1), 0),
    COALESCE((SELECT value_after_sen FROM inventory_stock_movements
              WHERE item_id = inventory_items.id ORDER BY id DESC LIMIT 1), 0),
    COALESCE((SELECT SUM(qty_milli) FROM inventory_reservations
              WHERE item_id = inventory_items.id), 0)";
const MATERIAL_CATEGORIES: &str = "SELECT category_key FROM inventory_categories WHERE category_key = 'material' OR parent_key = 'material'";

/// Items over one SQLite connection.
pub(crate) struct SqliteItems<'a>(&'a Connection);

/// Whether `error` is a uniqueness rule (an item's name within its category).
pub(crate) fn is_duplicate(error: &rusqlite::Error) -> bool {
    error.sqlite_error().is_some_and(|e| {
        e.code == ErrorCode::ConstraintViolation
            && e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
    })
}

/// A movement about to be recorded.
pub(crate) struct NewMovement<'m> {
    pub(crate) kind: MovementKind,
    /// Signed.
    pub(crate) qty: Qty,
    pub(crate) balance_after: Qty,
    pub(crate) unit_cost: Money,
    /// Signed.
    pub(crate) value: Money,
    pub(crate) value_after: Money,
    pub(crate) reference: &'m str,
    pub(crate) ref_kind: Option<&'m str>,
    pub(crate) ref_id: Option<&'m str>,
    pub(crate) note: &'m str,
    pub(crate) recorded_at_ms: i64,
}

impl<'a> SqliteItems<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }

    pub(crate) fn conn(&self) -> &'a Connection {
        self.0
    }

    /// Runs `f` all or nothing. A savepoint, like the other modules, so it
    /// also works inside the caller's transaction (the composition root runs
    /// multi-module workflows in one).
    pub(crate) fn atomically<T, E: From<rusqlite::Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.0.execute_batch("SAVEPOINT inventory_op")?;
        match f() {
            Ok(out) => {
                self.0.execute_batch("RELEASE inventory_op")?;
                Ok(out)
            }
            Err(error) => {
                let _ = self
                    .0
                    .execute_batch("ROLLBACK TO inventory_op; RELEASE inventory_op");
                Err(error)
            }
        }
    }

    // --- Categories -------------------------------------------------------

    pub(crate) fn categories(&self) -> rusqlite::Result<Vec<crate::CategoryDto>> {
        let mut stmt = self
            .0
            .prepare("SELECT category.name, category.description, parent.name
                FROM inventory_categories AS category
                LEFT JOIN inventory_categories AS parent ON parent.category_key = category.parent_key
                ORDER BY COALESCE(category.parent_key, category.category_key),
                    category.parent_key IS NOT NULL, category.category_key")?;
        stmt.query_map([], |row| {
            Ok(crate::CategoryDto {
                name: row.get(0)?,
                description: row.get(1)?,
                parent: row.get(2)?,
            })
        })?
        .collect()
    }

    pub(crate) fn add_category(
        &self,
        category: &ItemCategory,
        description: &str,
        parent_key: Option<&str>,
    ) -> rusqlite::Result<bool> {
        Ok(self.0.execute(
            "INSERT INTO inventory_categories (category_key, name, description, parent_key)
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT(category_key) DO NOTHING",
            params![category.key(), category.as_str(), description, parent_key],
        )? > 0)
    }

    pub(crate) fn is_root_category(&self, key: &str) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM inventory_categories WHERE category_key = ?1 AND parent_key IS NULL)",
            [key],
            |row| row.get(0),
        )
    }

    pub(crate) fn has_subcategories(&self, category: &ItemCategory) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM inventory_categories WHERE parent_key = ?1)",
            [category.key()],
            |row| row.get(0),
        )
    }

    pub(crate) fn category(&self, category: &ItemCategory) -> rusqlite::Result<Option<String>> {
        self.0
            .query_row(
                "SELECT name FROM inventory_categories WHERE category_key = ?1",
                [category.key()],
                |row| row.get(0),
            )
            .optional()
    }

    pub(crate) fn update_category(
        &self,
        previous: &ItemCategory,
        category: &ItemCategory,
        description: &str,
        parent_key: Option<&str>,
    ) -> rusqlite::Result<bool> {
        Ok(self.0.execute(
            "UPDATE OR IGNORE inventory_categories SET category_key = ?2, name = ?3,
             description = ?4, parent_key = COALESCE(?5, parent_key) WHERE category_key = ?1",
            params![
                previous.key(),
                category.key(),
                category.as_str(),
                description,
                parent_key
            ],
        )? > 0)
    }

    pub(crate) fn material_name_conflict(
        &self,
        category: &ItemCategory,
    ) -> rusqlite::Result<Option<(String, String)>> {
        self.0
            .query_row(
                &format!(
                    "SELECT material.name, material.category FROM inventory_items AS item
                    JOIN inventory_items AS material ON material.name_key = item.name_key
                    WHERE item.category_key = ?1 AND material.category_key != ?1
                    AND material.category_key IN ({MATERIAL_CATEGORIES}) LIMIT 1"
                ),
                [category.key()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
    }

    pub(crate) fn move_category_items(
        &self,
        previous: &ItemCategory,
        category: &ItemCategory,
        now: i64,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE inventory_items SET category_key = ?2, category = ?3, updated_at_ms = ?4
             WHERE category_key = ?1 AND category != ?3",
            params![previous.key(), category.key(), category.as_str(), now],
        )?;
        Ok(())
    }

    pub(crate) fn delete_empty_category(&self, category: &ItemCategory) -> rusqlite::Result<bool> {
        Ok(self.0.execute(
            "DELETE FROM inventory_categories WHERE category_key = ?1
             AND NOT EXISTS (SELECT 1 FROM inventory_items WHERE category_key = ?1)",
            [category.key()],
        )? > 0)
    }

    pub(crate) fn is_material_category(&self, category: &ItemCategory) -> rusqlite::Result<bool> {
        self.0.query_row(
            &format!("SELECT ?1 IN ({MATERIAL_CATEGORIES})"),
            [category.key()],
            |row| row.get(0),
        )
    }

    /// How many wristbands reserve items of `category`.
    pub(crate) fn category_reservations(&self, category: &ItemCategory) -> rusqlite::Result<u32> {
        self.0.query_row(
            "SELECT COUNT(*) FROM inventory_reservations AS reservation
             JOIN inventory_items AS item ON item.id = reservation.item_id
             WHERE item.category_key = ?1",
            [category.key()],
            |row| row.get(0),
        )
    }

    // --- Items ------------------------------------------------------------

    /// Every item, by category then name, ignoring case.
    pub(crate) fn all(&self) -> rusqlite::Result<Vec<Item>> {
        let mut stmt = self.0.prepare(&format!(
            "SELECT {COLUMNS} FROM inventory_items ORDER BY category_key, name_key"
        ))?;
        stmt.query_map([], read)?.collect()
    }

    pub(crate) fn stock_value_sen(&self) -> rusqlite::Result<i64> {
        self.0.query_row(
            "SELECT COALESCE(SUM((SELECT value_after_sen FROM inventory_stock_movements
                    WHERE item_id = inventory_items.id ORDER BY id DESC LIMIT 1)), 0)
             FROM inventory_items",
            [],
            |row| row.get(0),
        )
    }

    pub(crate) fn find(&self, id: ItemId) -> rusqlite::Result<Option<Item>> {
        self.0
            .query_row(
                &format!("SELECT {COLUMNS} FROM inventory_items WHERE id = ?1"),
                [id.to_string()],
                read,
            )
            .optional()
    }

    pub(crate) fn find_material(&self, name: &ItemName) -> rusqlite::Result<Option<Item>> {
        self.0
            .query_row(
                &format!(
                    "SELECT {COLUMNS} FROM inventory_items
                WHERE category_key IN ({MATERIAL_CATEGORIES}) AND name_key = ?1"
                ),
                [name.key()],
                read,
            )
            .optional()
    }

    /// Whether another item than `except` has `code`, ignoring case.
    pub(crate) fn code_taken(&self, code: &ItemCode, except: ItemId) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM inventory_items WHERE code_key = ?1 AND id != ?2)",
            params![code.key(), except.to_string()],
            |row| row.get(0),
        )
    }

    /// Every item code, as stored.
    pub(crate) fn codes(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.0.prepare("SELECT code FROM inventory_items")?;
        stmt.query_map([], |row| row.get(0))?.collect()
    }

    pub(crate) fn insert(&self, item: &Item) -> rusqlite::Result<()> {
        self.0.execute(
            "INSERT INTO inventory_items
                (id, name, name_key, category, category_key, created_at_ms, updated_at_ms, uom,
                 specifications, code, code_key, min_stock_milli)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.name.key(),
                item.category.as_str(),
                item.category.key(),
                item.created_at_ms,
                item.updated_at_ms,
                item.uom,
                item.specifications,
                item.code.as_str(),
                item.code.key(),
                item.min_stock.0,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update(&self, item: &Item) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE inventory_items SET name = ?2, name_key = ?3, category = ?4,
                category_key = ?5, updated_at_ms = ?6, uom = ?7, specifications = ?8,
                code = ?9, code_key = ?10, min_stock_milli = ?11
             WHERE id = ?1",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.name.key(),
                item.category.as_str(),
                item.category.key(),
                item.updated_at_ms,
                item.uom,
                item.specifications,
                item.code.as_str(),
                item.code.key(),
                item.min_stock.0,
            ],
        )?;
        Ok(())
    }

    /// Deletes the item and its lines in draft opnames.
    pub(crate) fn delete(&self, id: ItemId) -> rusqlite::Result<()> {
        self.0.execute(
            "DELETE FROM inventory_opname_lines WHERE item_id = ?1 AND opname_id IN
                (SELECT id FROM inventory_opnames WHERE status = 'draft')",
            [id.to_string()],
        )?;
        self.0.execute(
            "DELETE FROM inventory_items WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    }

    // --- Movements --------------------------------------------------------

    pub(crate) fn insert_movement(
        &self,
        item: &Item,
        m: &NewMovement<'_>,
    ) -> rusqlite::Result<i64> {
        self.0.execute(
            "INSERT INTO inventory_stock_movements
                (item_id, item_code, item_name, item_category, kind, qty_milli,
                 balance_after_milli, unit_cost_sen, value_sen, value_after_sen, reference,
                 ref_kind, ref_id, note, recorded_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                item.id.to_string(),
                item.code.as_str(),
                item.name.as_str(),
                item.category.as_str(),
                m.kind.as_str(),
                m.qty.0,
                m.balance_after.0,
                m.unit_cost.0,
                m.value.0,
                m.value_after.0,
                m.reference,
                m.ref_kind,
                m.ref_id,
                m.note,
                m.recorded_at_ms,
            ],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub(crate) fn movements(
        &self,
        dates: Option<(i64, i64)>,
    ) -> rusqlite::Result<Vec<StockMovement>> {
        let mut stmt = self.0.prepare(
            "SELECT id, item_code, item_name, item_category, kind, qty_milli,
                balance_after_milli, unit_cost_sen, value_sen, reference, note, recorded_at_ms
             FROM inventory_stock_movements
             WHERE (?1 IS NULL OR recorded_at_ms BETWEEN ?1 AND ?2) ORDER BY id DESC",
        )?;
        let (from, to) = dates.unzip();
        stmt.query_map(params![from, to], |row| {
            Ok(StockMovement {
                id: row.get(0)?,
                item_code: row.get(1)?,
                item_name: row.get(2)?,
                item_category: row.get(3)?,
                kind: MovementKind::parse(&row.get::<_, String>(4)?).ok_or_else(|| bad(4)(()))?,
                qty: Qty(row.get(5)?),
                balance_after: Qty(row.get(6)?),
                unit_cost: Money(row.get(7)?),
                value: Money(row.get(8)?),
                reference: row.get(9)?,
                note: row.get(10)?,
                recorded_at_ms: row.get(11)?,
            })
        })?
        .collect()
    }

    // --- Reservations -----------------------------------------------------

    pub(crate) fn reserve(
        &self,
        wristband_id: &str,
        item: ItemId,
        qty: Qty,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "INSERT INTO inventory_reservations (wristband_id, item_id, qty_milli)
             VALUES (?1, ?2, ?3) ON CONFLICT(wristband_id) DO UPDATE
             SET item_id = excluded.item_id, qty_milli = excluded.qty_milli",
            params![wristband_id, item.to_string(), qty.0],
        )?;
        Ok(())
    }

    pub(crate) fn unreserve(&self, wristband_id: &str) -> rusqlite::Result<()> {
        self.0.execute(
            "DELETE FROM inventory_reservations WHERE wristband_id = ?1",
            [wristband_id],
        )?;
        Ok(())
    }

    pub(crate) fn clear_reservations(&self) -> rusqlite::Result<()> {
        self.0.execute("DELETE FROM inventory_reservations", [])?;
        Ok(())
    }

    /// The quantity `wristband_id` reserves of `item` (0 if none).
    pub(crate) fn reservation(&self, wristband_id: &str, item: ItemId) -> rusqlite::Result<Qty> {
        self.0
            .query_row(
                "SELECT qty_milli FROM inventory_reservations
                 WHERE wristband_id = ?1 AND item_id = ?2",
                params![wristband_id, item.to_string()],
                |row| row.get(0),
            )
            .optional()
            .map(|qty| Qty(qty.unwrap_or(0)))
    }

    /// How many wristbands reserve `item`.
    pub(crate) fn reservations_of(&self, item: ItemId) -> rusqlite::Result<u32> {
        self.0.query_row(
            "SELECT COUNT(*) FROM inventory_reservations WHERE item_id = ?1",
            [item.to_string()],
            |row| row.get(0),
        )
    }
}

/// A row as an item; a stored value that no longer passes the rules is a
/// conversion failure.
fn read(row: &Row<'_>) -> rusqlite::Result<Item> {
    let id: String = row.get(0)?;
    Ok(Item {
        id: id.parse().map_err(bad(0))?,
        name: ItemName::parse(&row.get::<_, String>(1)?).map_err(bad(1))?,
        category: ItemCategory::parse(&row.get::<_, String>(2)?).map_err(bad(2))?,
        created_at_ms: row.get(3)?,
        updated_at_ms: row.get(4)?,
        uom: row.get(5)?,
        specifications: row.get(6)?,
        code: ItemCode::parse(&row.get::<_, String>(7)?).map_err(bad(7))?,
        min_stock: Qty(row.get(8)?),
        on_hand: Qty(row.get(9)?),
        value: Money(row.get(10)?),
        reserved: Qty(row.get(11)?),
    })
}

/// The error for column `index` when its stored value breaks a rule.
pub(crate) fn bad<E>(index: usize) -> impl Fn(E) -> rusqlite::Error {
    move |_| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            "an inventory value breaks its rules".into(),
        )
    }
}
