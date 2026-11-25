//! The public use cases of the inventory module.

use kemxtri_kernel::clock::Clock;
use rusqlite::Connection;

use super::dto::{ItemDto, ItemInput};
use super::error::InventoryError;
use crate::domain::{Item, ItemCategory, ItemId, ItemName};
use crate::infrastructure::sqlite::{SqliteItems, is_duplicate};

/// Inventory use cases over one SQLite connection.
pub struct Inventory<'a> {
    repo: SqliteItems<'a>,
    clock: &'a dyn Clock,
}

impl<'a> Inventory<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]).
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqliteItems::new(conn),
            clock,
        }
    }

    /// Every item, by category then name, ignoring case.
    pub fn list_items(&self) -> Result<Vec<ItemDto>, InventoryError> {
        Ok(self.repo.all()?.into_iter().map(to_dto).collect())
    }

    pub fn add_item(&self, input: ItemInput) -> Result<ItemDto, InventoryError> {
        let now = self.clock.now_unix_ms();
        let item = Item {
            id: ItemId::new(),
            name: ItemName::parse(&input.name)?,
            category: ItemCategory::parse(&input.category)?,
            created_at_ms: now,
            updated_at_ms: now,
        };
        match self.repo.insert(&item) {
            Err(error) if is_duplicate(&error) => Err(self.duplicate(&item)),
            result => Ok(result.map(|()| to_dto(item))?),
        }
    }

    pub fn update_item(&self, id: &str, input: ItemInput) -> Result<ItemDto, InventoryError> {
        let name = ItemName::parse(&input.name)?;
        let category = ItemCategory::parse(&input.category)?;
        let mut item = self.repo.find(item_id(id)?)?.ok_or_else(|| not_found(id))?;
        item.name = name;
        item.category = category;
        item.updated_at_ms = self.clock.now_unix_ms();
        match self.repo.update(&item) {
            Err(error) if is_duplicate(&error) => Err(self.duplicate(&item)),
            result => Ok(result.map(|()| to_dto(item))?),
        }
    }

    /// Deletes the items; ids already gone are skipped. Wristbands keep the
    /// material name they were saved with.
    pub fn delete_items(&self, ids: &[String]) -> Result<(), InventoryError> {
        for id in ids {
            self.repo.delete(item_id(id)?)?;
        }
        Ok(())
    }

    /// The clash with the stored item that has `item`'s name and category,
    /// named as that item is spelled.
    fn duplicate(&self, item: &Item) -> InventoryError {
        let stored = self.repo.all().ok().and_then(|items| {
            items.into_iter().find(|other| {
                other.id != item.id
                    && other.name.key() == item.name.key()
                    && other.category.key() == item.category.key()
            })
        });
        let shown = stored.as_ref().unwrap_or(item);
        InventoryError::Duplicate {
            name: shown.name.as_str().to_owned(),
            category: shown.category.as_str().to_owned(),
        }
    }
}

fn item_id(id: &str) -> Result<ItemId, InventoryError> {
    id.parse().map_err(|_| not_found(id))
}

fn not_found(id: &str) -> InventoryError {
    InventoryError::NotFound { id: id.to_owned() }
}

fn to_dto(item: Item) -> ItemDto {
    ItemDto {
        id: item.id.to_string(),
        name: item.name.as_str().to_owned(),
        category: item.category.as_str().to_owned(),
        created_at_ms: item.created_at_ms as f64,
        updated_at_ms: item.updated_at_ms as f64,
    }
}
