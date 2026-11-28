//! SQLite storage for items and stock movements.

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::domain::{Item, ItemCategory, ItemId, ItemName, StockMovement};

// The latest movement is the source of truth for the current stock.
const COLUMNS: &str = "id, name, category, created_at_ms, updated_at_ms,
    COALESCE((SELECT balance_after FROM inventory_stock_movements
              WHERE item_id = inventory_items.id ORDER BY id DESC LIMIT 1), 0), uom, specifications";
const MATERIAL_CATEGORIES: &str = "SELECT category_key FROM inventory_categories WHERE category_key = 'material' OR parent_key = 'material'";

/// Items over one SQLite connection.
pub(crate) struct SqliteItems<'a>(&'a Connection);

/// Whether `error` is the name-within-category uniqueness rule.
pub(crate) fn is_duplicate(error: &rusqlite::Error) -> bool {
    error.sqlite_error().is_some_and(|e| {
        e.code == ErrorCode::ConstraintViolation
            && e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
    })
}

impl<'a> SqliteItems<'a> {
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

    pub(crate) fn is_material_category(&self, category: &ItemCategory) -> rusqlite::Result<bool> {
        self.0.query_row(
            &format!("SELECT ?1 IN ({MATERIAL_CATEGORIES})"),
            [category.key()],
            |row| row.get(0),
        )
    }

    pub(crate) fn wristband_allocation(&self, id: &str) -> rusqlite::Result<Option<(Item, u32)>> {
        let allocation: Option<(String, u32)> = self.0.query_row(
            "SELECT item_id, quantity FROM inventory_wristband_allocations WHERE wristband_id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        allocation
            .map(|(id, quantity)| {
                let item = self
                    .find(id.parse().map_err(bad(0))?)?
                    .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
                Ok((item, quantity))
            })
            .transpose()
    }

    pub(crate) fn save_allocation(
        &self,
        id: &str,
        item: ItemId,
        quantity: u32,
    ) -> rusqlite::Result<()> {
        if quantity == 0 {
            return self.forget_allocation(id);
        }
        self.0.execute(
            "INSERT INTO inventory_wristband_allocations (wristband_id, item_id, quantity)
             VALUES (?1, ?2, ?3) ON CONFLICT(wristband_id) DO UPDATE
             SET item_id = excluded.item_id, quantity = excluded.quantity",
            params![id, item.to_string(), quantity],
        )?;
        Ok(())
    }

    pub(crate) fn forget_allocation(&self, id: &str) -> rusqlite::Result<()> {
        self.0.execute(
            "DELETE FROM inventory_wristband_allocations WHERE wristband_id = ?1",
            [id],
        )?;
        Ok(())
    }

    pub(crate) fn has_allocations(&self, item: ItemId) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM inventory_wristband_allocations WHERE item_id = ?1)",
            [item.to_string()],
            |row| row.get(0),
        )
    }

    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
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

    /// Every item, by category then name, ignoring case.
    pub(crate) fn all(&self) -> rusqlite::Result<Vec<Item>> {
        let mut stmt = self.0.prepare(&format!(
            "SELECT {COLUMNS} FROM inventory_items ORDER BY category_key, name_key"
        ))?;
        stmt.query_map([], read)?.collect()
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

    pub(crate) fn insert(&self, item: &Item) -> rusqlite::Result<()> {
        self.0.execute(
            "INSERT INTO inventory_items
                (id, name, name_key, category, category_key, created_at_ms, updated_at_ms, uom, specifications)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.name.key(),
                item.category.as_str(),
                item.category.key(),
                item.created_at_ms,
                item.updated_at_ms,
                item.uom,
                item.specifications
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update(&self, item: &Item) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE inventory_items SET name = ?2, name_key = ?3, category = ?4,
                category_key = ?5, updated_at_ms = ?6, uom = ?7, specifications = ?8
             WHERE id = ?1",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.name.key(),
                item.category.as_str(),
                item.category.key(),
                item.updated_at_ms,
                item.uom,
                item.specifications
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete(&self, id: ItemId) -> rusqlite::Result<()> {
        self.0.execute(
            "DELETE FROM inventory_items WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    }

    pub(crate) fn insert_movement(
        &self,
        item: &Item,
        delta: i64,
        balance_after: u32,
        note: &str,
        recorded_at_ms: i64,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "INSERT INTO inventory_stock_movements
                (item_id, item_name, item_category, delta, balance_after, note, recorded_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.category.as_str(),
                delta,
                balance_after,
                note,
                recorded_at_ms,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn movements(&self) -> rusqlite::Result<Vec<StockMovement>> {
        let mut stmt = self.0.prepare(
            "SELECT id, item_name, item_category, delta, balance_after, note, recorded_at_ms
             FROM inventory_stock_movements ORDER BY id DESC",
        )?;
        stmt.query_map([], |row| {
            Ok(StockMovement {
                id: row.get(0)?,
                item_name: row.get(1)?,
                item_category: row.get(2)?,
                delta: row.get(3)?,
                balance_after: row.get(4)?,
                note: row.get(5)?,
                recorded_at_ms: row.get(6)?,
            })
        })?
        .collect()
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
        stock_on_hand: row.get(5)?,
        uom: row.get(6)?,
        specifications: row.get(7)?,
    })
}

/// The error for column `index` when its stored value breaks a rule.
fn bad<E>(index: usize) -> impl Fn(E) -> rusqlite::Error {
    move |_| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            "an inventory value breaks its rules".into(),
        )
    }
}
