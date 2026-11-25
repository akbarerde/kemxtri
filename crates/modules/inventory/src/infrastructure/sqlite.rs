//! The `inventory_items` table.

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::domain::{Item, ItemCategory, ItemId, ItemName};

const COLUMNS: &str = "id, name, category, created_at_ms, updated_at_ms";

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
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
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
                (id, name, name_key, category, category_key, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.name.key(),
                item.category.as_str(),
                item.category.key(),
                item.created_at_ms,
                item.updated_at_ms
            ],
        )?;
        Ok(())
    }

    pub(crate) fn update(&self, item: &Item) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE inventory_items SET name = ?2, name_key = ?3, category = ?4,
                category_key = ?5, updated_at_ms = ?6
             WHERE id = ?1",
            params![
                item.id.to_string(),
                item.name.as_str(),
                item.name.key(),
                item.category.as_str(),
                item.category.key(),
                item.updated_at_ms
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
