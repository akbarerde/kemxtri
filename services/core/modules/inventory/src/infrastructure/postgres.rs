//! PostgreSQL storage for items, stock movements and reservations.
//!
//! Text is ordered as bytes (`COLLATE "C"`), as SQLite did, so lists keep
//! their order. Writes that decide from stock on hand read the item with
//! `FOR UPDATE`, so two transactions never post from the same balance.

use ::postgres::Row;
use kemxtri_postgres::{Audit, Tx};

use crate::domain::{
    Item, ItemCategory, ItemCode, ItemId, ItemName, Money, MovementKind, Qty, StockMovement,
};

// The newest movement is the source of truth for on hand and value;
// reservations are summed per item.
const COLUMNS: &str = "id, name, category, created_at_ms, updated_at_ms, uom, specifications,
    code, min_stock_milli,
    COALESCE((SELECT balance_after_milli FROM inventory.stock_movements
              WHERE item_id = items.id ORDER BY id DESC LIMIT 1), 0),
    COALESCE((SELECT value_after_sen FROM inventory.stock_movements
              WHERE item_id = items.id ORDER BY id DESC LIMIT 1), 0),
    COALESCE((SELECT SUM(qty_milli) FROM inventory.reservations
              WHERE item_id = items.id), 0)::BIGINT,
    version";
const MATERIAL_CATEGORIES: &str = "SELECT category_key FROM inventory.categories WHERE category_key = 'material' OR parent_key = 'material'";

/// Why a storage call failed.
#[derive(Debug)]
pub(crate) enum StoreError {
    Postgres(::postgres::Error),
    /// A stored value no longer passes its rules.
    Corrupt(&'static str),
}

impl From<::postgres::Error> for StoreError {
    fn from(error: ::postgres::Error) -> Self {
        Self::Postgres(error)
    }
}

type Stored<T> = Result<T, StoreError>;

/// Whether `error` is a uniqueness rule (an item's name within its category).
pub(crate) fn is_duplicate(error: &StoreError) -> bool {
    matches!(error, StoreError::Postgres(error) if kemxtri_postgres::is_unique_violation(error))
}

/// What an update did.
pub(crate) enum Saved {
    Done,
    /// The record is no longer at the version the caller loaded.
    Stale,
}

/// Items over one transaction.
pub(crate) struct PgItems<'a, 'b> {
    tx: &'a Tx<'b>,
    audit: &'a Audit,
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

impl<'a, 'b> PgItems<'a, 'b> {
    pub(crate) fn new(tx: &'a Tx<'b>, audit: &'a Audit) -> Self {
        Self { tx, audit }
    }

    pub(crate) fn tx(&self) -> &'a Tx<'b> {
        self.tx
    }

    pub(crate) fn audit(&self) -> &'a Audit {
        self.audit
    }

    /// Runs `f` all or nothing. A savepoint, so it also works inside the
    /// caller's transaction (the server runs multi-module workflows in one).
    pub(crate) fn atomically<T, E: From<::postgres::Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.tx.atomically("inventory_op", f)
    }

    // --- Categories -------------------------------------------------------

    pub(crate) fn categories(&self) -> Stored<Vec<crate::CategoryDto>> {
        self.tx
            .query(
                "SELECT category.name, category.description, parent.name, category.version
                 FROM inventory.categories AS category
                 LEFT JOIN inventory.categories AS parent ON parent.category_key = category.parent_key
                 ORDER BY COALESCE(category.parent_key, category.category_key) COLLATE \"C\",
                    category.parent_key IS NOT NULL, category.category_key COLLATE \"C\"",
                &[],
            )?
            .iter()
            .map(|row| {
                Ok(crate::CategoryDto {
                    name: row.try_get(0)?,
                    description: row.try_get(1)?,
                    parent: row.try_get(2)?,
                    version: row.try_get::<_, i64>(3)? as f64,
                })
            })
            .collect()
    }

    pub(crate) fn add_category(
        &self,
        category: &ItemCategory,
        description: &str,
        parent_key: Option<&str>,
    ) -> Stored<bool> {
        Ok(self.tx.execute(
            "INSERT INTO inventory.categories
                (category_key, name, description, parent_key, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (category_key) DO NOTHING",
            &[
                &category.key(),
                &category.as_str(),
                &description,
                &parent_key,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )? > 0)
    }

    pub(crate) fn is_root_category(&self, key: &str) -> Stored<bool> {
        Ok(self
            .tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM inventory.categories
                 WHERE category_key = $1 AND parent_key IS NULL)",
                &[&key],
            )?
            .try_get(0)?)
    }

    pub(crate) fn has_subcategories(&self, category: &ItemCategory) -> Stored<bool> {
        Ok(self
            .tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM inventory.categories WHERE parent_key = $1)",
                &[&category.key()],
            )?
            .try_get(0)?)
    }

    /// The category's stored name and version.
    pub(crate) fn category(&self, category: &ItemCategory) -> Stored<Option<(String, i64)>> {
        self.category_with(category, "")
    }

    /// Like [`Self::category`], locking the row for an update.
    pub(crate) fn category_locked(&self, category: &ItemCategory) -> Stored<Option<(String, i64)>> {
        self.category_with(category, " FOR UPDATE")
    }

    fn category_with(&self, category: &ItemCategory, lock: &str) -> Stored<Option<(String, i64)>> {
        self.tx
            .query_opt(
                &format!(
                    "SELECT name, version FROM inventory.categories WHERE category_key = $1{lock}"
                ),
                &[&category.key()],
            )?
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
            .transpose()
    }

    /// `false` when `category`'s new key is taken by another category.
    pub(crate) fn update_category(
        &self,
        previous: &ItemCategory,
        category: &ItemCategory,
        description: &str,
        parent_key: Option<&str>,
    ) -> Stored<bool> {
        Ok(self.tx.execute(
            "UPDATE inventory.categories SET category_key = $2, name = $3,
             description = $4, parent_key = COALESCE($5::TEXT, parent_key),
             version = version + 1, changed_by = $6, changed_at_ms = $7
             WHERE category_key = $1
             AND NOT EXISTS (SELECT 1 FROM inventory.categories
                             WHERE category_key = $2 AND category_key <> $1)",
            &[
                &previous.key(),
                &category.key(),
                &category.as_str(),
                &description,
                &parent_key,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )? > 0)
    }

    pub(crate) fn material_name_conflict(
        &self,
        category: &ItemCategory,
    ) -> Stored<Option<(String, String)>> {
        self.tx
            .query_opt(
                &format!(
                    "SELECT material.name, material.category FROM inventory.items AS item
                    JOIN inventory.items AS material ON material.name_key = item.name_key
                    WHERE item.category_key = $1 AND material.category_key != $1
                    AND material.category_key IN ({MATERIAL_CATEGORIES}) LIMIT 1"
                ),
                &[&category.key()],
            )?
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
            .transpose()
    }

    pub(crate) fn move_category_items(
        &self,
        previous: &ItemCategory,
        category: &ItemCategory,
        now: i64,
    ) -> Stored<()> {
        self.tx.execute(
            "UPDATE inventory.items SET category_key = $2, category = $3, updated_at_ms = $4,
             version = version + 1, changed_by = $5, changed_at_ms = $6
             WHERE category_key = $1 AND category != $3",
            &[
                &previous.key(),
                &category.key(),
                &category.as_str(),
                &now,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete_empty_category(&self, category: &ItemCategory) -> Stored<bool> {
        Ok(self.tx.execute(
            "DELETE FROM inventory.categories WHERE category_key = $1
             AND NOT EXISTS (SELECT 1 FROM inventory.items WHERE category_key = $1)",
            &[&category.key()],
        )? > 0)
    }

    pub(crate) fn is_material_category(&self, category: &ItemCategory) -> Stored<bool> {
        Ok(self
            .tx
            .query_one(
                &format!("SELECT $1::TEXT IN ({MATERIAL_CATEGORIES})"),
                &[&category.key()],
            )?
            .try_get(0)?)
    }

    /// How many wristbands reserve items of `category`.
    pub(crate) fn category_reservations(&self, category: &ItemCategory) -> Stored<u32> {
        let count: i64 = self
            .tx
            .query_one(
                "SELECT COUNT(*) FROM inventory.reservations AS reservation
                 JOIN inventory.items AS item ON item.id = reservation.item_id
                 WHERE item.category_key = $1",
                &[&category.key()],
            )?
            .try_get(0)?;
        Ok(count as u32)
    }

    // --- Items ------------------------------------------------------------

    /// Every item, by category then name, ignoring case.
    pub(crate) fn all(&self) -> Stored<Vec<Item>> {
        self.tx
            .query(
                &format!(
                    "SELECT {COLUMNS} FROM inventory.items AS items
                     ORDER BY category_key COLLATE \"C\", name_key COLLATE \"C\""
                ),
                &[],
            )?
            .iter()
            .map(read)
            .collect()
    }

    pub(crate) fn stock_value_sen(&self) -> Stored<i64> {
        Ok(self
            .tx
            .query_one(
                "SELECT COALESCE(SUM((SELECT value_after_sen FROM inventory.stock_movements
                        WHERE item_id = items.id ORDER BY id DESC LIMIT 1)), 0)::BIGINT
                 FROM inventory.items AS items",
                &[],
            )?
            .try_get(0)?)
    }

    pub(crate) fn find(&self, id: ItemId) -> Stored<Option<Item>> {
        self.tx
            .query_opt(
                &format!("SELECT {COLUMNS} FROM inventory.items AS items WHERE id = $1"),
                &[&id.to_string()],
            )?
            .as_ref()
            .map(read)
            .transpose()
    }

    /// The item with its row locked, for a write that decides from its stock.
    ///
    /// The balance comes from the newest movement, read by a subquery that a
    /// `FOR UPDATE` which had to wait would evaluate on the snapshot taken
    /// before it waited. So the lock is taken first and the item is read by
    /// a new statement, which sees what the lock's previous holder committed.
    pub(crate) fn find_locked(&self, id: ItemId) -> Stored<Option<Item>> {
        self.tx.query_opt(
            "SELECT 1 FROM inventory.items WHERE id = $1 FOR UPDATE",
            &[&id.to_string()],
        )?;
        self.find(id)
    }

    /// The item with a share lock held until commit, for a document that is
    /// about to refer to it: a concurrent delete waits and then sees it.
    pub(crate) fn find_shared(&self, id: ItemId) -> Stored<Option<Item>> {
        self.tx.query_opt(
            "SELECT 1 FROM inventory.items WHERE id = $1 FOR SHARE",
            &[&id.to_string()],
        )?;
        self.find(id)
    }

    /// Locks the given items for update, in id order so two callers can't deadlock.
    pub(crate) fn lock_items(&self, ids: &[String]) -> Stored<()> {
        self.tx.execute(
            "SELECT id FROM inventory.items WHERE id = ANY($1) ORDER BY id FOR UPDATE",
            &[&ids],
        )?;
        Ok(())
    }

    /// The Material item named `name`, its row locked (see [`Self::find_locked`]).
    pub(crate) fn find_material_locked(&self, name: &ItemName) -> Stored<Option<Item>> {
        self.tx.query_opt(
            &format!(
                "SELECT 1 FROM inventory.items
                 WHERE category_key IN ({MATERIAL_CATEGORIES}) AND name_key = $1 FOR UPDATE"
            ),
            &[&name.key()],
        )?;
        self.find_material(name)
    }

    pub(crate) fn find_material(&self, name: &ItemName) -> Stored<Option<Item>> {
        self.tx
            .query_opt(
                &format!(
                    "SELECT {COLUMNS} FROM inventory.items AS items
                     WHERE category_key IN ({MATERIAL_CATEGORIES}) AND name_key = $1"
                ),
                &[&name.key()],
            )?
            .as_ref()
            .map(read)
            .transpose()
    }

    /// Whether another item than `except` has `code`, ignoring case.
    pub(crate) fn code_taken(&self, code: &ItemCode, except: ItemId) -> Stored<bool> {
        Ok(self
            .tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM inventory.items WHERE code_key = $1 AND id != $2)",
                &[&code.key(), &except.to_string()],
            )?
            .try_get(0)?)
    }

    /// Every item code, as stored.
    pub(crate) fn codes(&self) -> Stored<Vec<String>> {
        self.tx
            .query("SELECT code FROM inventory.items", &[])?
            .iter()
            .map(|row| Ok(row.try_get(0)?))
            .collect()
    }

    pub(crate) fn insert(&self, item: &Item) -> Stored<()> {
        self.tx.execute(
            "INSERT INTO inventory.items
                (id, name, name_key, category, category_key, created_at_ms, updated_at_ms, uom,
                 specifications, code, code_key, min_stock_milli, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
            &[
                &item.id.to_string(),
                &item.name.as_str(),
                &item.name.key(),
                &item.category.as_str(),
                &item.category.key(),
                &item.created_at_ms,
                &item.updated_at_ms,
                &item.uom,
                &item.specifications,
                &item.code.as_str(),
                &item.code.key(),
                &item.min_stock.0,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update(&self, item: &Item, expected: Option<i64>) -> Stored<Saved> {
        let rows = self.tx.execute(
            "UPDATE inventory.items SET name = $2, name_key = $3, category = $4,
                category_key = $5, updated_at_ms = $6, uom = $7, specifications = $8,
                code = $9, code_key = $10, min_stock_milli = $11,
                version = version + 1, changed_by = $12, changed_at_ms = $13
             WHERE id = $1 AND ($14::BIGINT IS NULL OR version = $14)",
            &[
                &item.id.to_string(),
                &item.name.as_str(),
                &item.name.key(),
                &item.category.as_str(),
                &item.category.key(),
                &item.updated_at_ms,
                &item.uom,
                &item.specifications,
                &item.code.as_str(),
                &item.code.key(),
                &item.min_stock.0,
                &self.audit.user_id,
                &self.audit.at_ms,
                &expected,
            ],
        )?;
        Ok(if rows == 0 { Saved::Stale } else { Saved::Done })
    }

    /// Deletes the item and its lines in draft opnames.
    pub(crate) fn delete(&self, id: ItemId) -> Stored<()> {
        self.tx.execute(
            "DELETE FROM inventory.opname_lines WHERE item_id = $1 AND opname_id IN
                (SELECT id FROM inventory.opnames WHERE status = 'draft')",
            &[&id.to_string()],
        )?;
        self.tx.execute(
            "DELETE FROM inventory.items WHERE id = $1",
            &[&id.to_string()],
        )?;
        Ok(())
    }

    // --- Movements --------------------------------------------------------

    pub(crate) fn insert_movement(&self, item: &Item, m: &NewMovement<'_>) -> Stored<i64> {
        Ok(self
            .tx
            .query_one(
                "INSERT INTO inventory.stock_movements
                (item_id, item_code, item_name, item_category, kind, qty_milli,
                 balance_after_milli, unit_cost_sen, value_sen, value_after_sen, reference,
                 ref_kind, ref_id, note, recorded_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
             RETURNING id",
                &[
                    &item.id.to_string(),
                    &item.code.as_str(),
                    &item.name.as_str(),
                    &item.category.as_str(),
                    &m.kind.as_str(),
                    &m.qty.0,
                    &m.balance_after.0,
                    &m.unit_cost.0,
                    &m.value.0,
                    &m.value_after.0,
                    &m.reference,
                    &m.ref_kind,
                    &m.ref_id,
                    &m.note,
                    &m.recorded_at_ms,
                    &self.audit.user_id,
                    &self.audit.at_ms,
                ],
            )?
            .try_get(0)?)
    }

    pub(crate) fn movements(&self, dates: Option<(i64, i64)>) -> Stored<Vec<StockMovement>> {
        let (from, to) = dates.unzip();
        self.tx
            .query(
                "SELECT id, item_code, item_name, item_category, kind, qty_milli,
                    balance_after_milli, unit_cost_sen, value_sen, reference, note, recorded_at_ms
                 FROM inventory.stock_movements
                 WHERE ($1::BIGINT IS NULL OR recorded_at_ms BETWEEN $1::BIGINT AND $2::BIGINT)
                 ORDER BY id DESC",
                &[&from, &to],
            )?
            .iter()
            .map(|row| {
                Ok(StockMovement {
                    id: row.try_get(0)?,
                    item_code: row.try_get(1)?,
                    item_name: row.try_get(2)?,
                    item_category: row.try_get(3)?,
                    kind: MovementKind::parse(&row.try_get::<_, String>(4)?)
                        .ok_or(StoreError::Corrupt("a movement kind"))?,
                    qty: Qty(row.try_get(5)?),
                    balance_after: Qty(row.try_get(6)?),
                    unit_cost: Money(row.try_get(7)?),
                    value: Money(row.try_get(8)?),
                    reference: row.try_get(9)?,
                    note: row.try_get(10)?,
                    recorded_at_ms: row.try_get(11)?,
                })
            })
            .collect()
    }

    // --- Reservations -----------------------------------------------------

    pub(crate) fn reserve(&self, wristband_id: &str, item: ItemId, qty: Qty) -> Stored<()> {
        self.tx.execute(
            "INSERT INTO inventory.reservations
                (wristband_id, item_id, qty_milli, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5) ON CONFLICT (wristband_id) DO UPDATE
             SET item_id = EXCLUDED.item_id, qty_milli = EXCLUDED.qty_milli,
                 changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms",
            &[
                &wristband_id,
                &item.to_string(),
                &qty.0,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn unreserve(&self, wristband_id: &str) -> Stored<()> {
        self.tx.execute(
            "DELETE FROM inventory.reservations WHERE wristband_id = $1",
            &[&wristband_id],
        )?;
        Ok(())
    }

    pub(crate) fn clear_reservations(&self) -> Stored<()> {
        self.tx.execute("DELETE FROM inventory.reservations", &[])?;
        Ok(())
    }

    /// The quantity `wristband_id` reserves of `item` (0 if none).
    pub(crate) fn reservation(&self, wristband_id: &str, item: ItemId) -> Stored<Qty> {
        Ok(Qty(self
            .tx
            .query_opt(
                "SELECT qty_milli FROM inventory.reservations
                 WHERE wristband_id = $1 AND item_id = $2",
                &[&wristband_id, &item.to_string()],
            )?
            .map(|row| row.try_get::<_, i64>(0))
            .transpose()?
            .unwrap_or(0)))
    }

    /// How many wristbands reserve `item`.
    pub(crate) fn reservations_of(&self, item: ItemId) -> Stored<u32> {
        let count: i64 = self
            .tx
            .query_one(
                "SELECT COUNT(*) FROM inventory.reservations WHERE item_id = $1",
                &[&item.to_string()],
            )?
            .try_get(0)?;
        Ok(count as u32)
    }
}

fn bad<E>(what: &'static str) -> impl Fn(E) -> StoreError {
    move |_| StoreError::Corrupt(what)
}

/// A row as an item; a stored value that no longer passes the rules is
/// refused.
fn read(row: &Row) -> Stored<Item> {
    Ok(Item {
        id: row
            .try_get::<_, String>(0)?
            .parse()
            .map_err(bad("an item id"))?,
        name: ItemName::parse(&row.try_get::<_, String>(1)?).map_err(bad("an item name"))?,
        category: ItemCategory::parse(&row.try_get::<_, String>(2)?)
            .map_err(bad("an item category"))?,
        created_at_ms: row.try_get(3)?,
        updated_at_ms: row.try_get(4)?,
        uom: row.try_get(5)?,
        specifications: row.try_get(6)?,
        code: ItemCode::parse(&row.try_get::<_, String>(7)?).map_err(bad("an item code"))?,
        min_stock: Qty(row.try_get(8)?),
        on_hand: Qty(row.try_get(9)?),
        value: Money(row.try_get(10)?),
        reserved: Qty(row.try_get(11)?),
        version: row.try_get(12)?,
    })
}
