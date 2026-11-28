//! The public use cases of the inventory module.

use kemxtri_kernel::clock::Clock;
use kemxtri_kernel::message::Message;
use rusqlite::Connection;

use super::dto::{
    CategoryDto, ItemDto, ItemInput, StockDirection, StockMovementDto, StockMovementInput,
};
use super::error::InventoryError;
use crate::domain::{
    DomainError, Item, ItemCategory, ItemId, ItemName, MATERIAL_CATEGORY, STOCK_NOTE_MAX,
    StockMovement, bounded_text,
};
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

    pub fn list_categories(&self) -> Result<Vec<CategoryDto>, InventoryError> {
        Ok(self.repo.categories()?)
    }

    pub fn add_category(&self, input: CategoryDto) -> Result<(), InventoryError> {
        let (category, description) = category_details(&input)?;
        self.repo.atomically(|| {
            let repo = &self.repo;
            let parent_key = input
                .parent
                .as_deref()
                .map(ItemCategory::parse)
                .transpose()?
                .map(|parent| parent.key());
            if let Some(key) = &parent_key
                && !repo.is_root_category(key)?
            {
                return Err(InventoryError::InvalidParentCategory);
            }
            if !repo.add_category(&category, &description, parent_key.as_deref())? {
                return Err(InventoryError::DuplicateCategory);
            }
            Ok(())
        })
    }

    pub fn update_category(&self, name: &str, input: CategoryDto) -> Result<(), InventoryError> {
        let (category, description) = category_details(&input)?;
        self.repo.atomically(|| {
            let repo = &self.repo;
            let previous = ItemCategory::parse(name)?;
            let stored = repo
                .category(&previous)?
                .ok_or(InventoryError::UnknownCategory)?;
            if stored == MATERIAL_CATEGORY && category.as_str() != MATERIAL_CATEGORY {
                return Err(InventoryError::ReservedCategory);
            }
            let parent_key = input
                .parent
                .as_deref()
                .map(ItemCategory::parse)
                .transpose()?
                .map(|parent| parent.key());
            if let Some(key) = &parent_key {
                if repo.is_root_category(&previous.key())? || !repo.is_root_category(key)? {
                    return Err(InventoryError::InvalidParentCategory);
                }
                if key == &MATERIAL_CATEGORY.to_lowercase()
                    && let Some((name, category)) = repo.material_name_conflict(&previous)?
                {
                    return Err(InventoryError::Duplicate { name, category });
                }
            }
            if !repo.update_category(&previous, &category, &description, parent_key.as_deref())? {
                return Err(InventoryError::DuplicateCategory);
            }
            if stored != category.as_str() {
                repo.move_category_items(&previous, &category, self.clock.now_unix_ms())?;
            }
            Ok(())
        })
    }

    /// Remove empty categories as a single transaction.
    pub fn delete_categories(&self, names: &[String]) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            let repo = &self.repo;
            for name in names {
                let category = ItemCategory::parse(name)?;
                let Some(stored) = repo.category(&category)? else {
                    continue;
                };
                if stored == MATERIAL_CATEGORY {
                    return Err(InventoryError::ReservedCategory);
                }
                if repo.has_subcategories(&category)? {
                    return Err(InventoryError::CategoryHasChildren { name: stored });
                }
                if !repo.delete_empty_category(&category)? {
                    return Err(InventoryError::CategoryInUse { name: stored });
                }
            }
            Ok(())
        })
    }

    fn existing_category(&self, name: &str) -> Result<ItemCategory, InventoryError> {
        let category = ItemCategory::parse(name)?;
        let name = self
            .repo
            .category(&category)?
            .ok_or(InventoryError::UnknownCategory)?;
        Ok(ItemCategory::parse(&name)?)
    }

    pub fn add_item(&self, input: ItemInput) -> Result<ItemDto, InventoryError> {
        let now = self.clock.now_unix_ms();
        let item = Item {
            specifications: item_specifications(&input.specifications)?,
            uom: validate_uom(&input.uom, None)?,
            id: ItemId::new(),
            name: ItemName::parse(&input.name)?,
            category: self.existing_category(&input.category)?,
            created_at_ms: now,
            updated_at_ms: now,
            stock_on_hand: 0,
        };
        self.check_material_name(&item)?;
        match self.repo.insert(&item) {
            Err(error) if is_duplicate(&error) => Err(self.duplicate(&item)),
            result => Ok(result.map(|()| to_dto(item))?),
        }
    }

    pub fn update_item(&self, id: &str, input: ItemInput) -> Result<ItemDto, InventoryError> {
        let name = ItemName::parse(&input.name)?;
        let category = self.existing_category(&input.category)?;
        let mut item = self.repo.find(item_id(id)?)?.ok_or_else(|| not_found(id))?;
        item.name = name;
        item.category = category;
        item.uom = validate_uom(&input.uom, Some(&item.uom))?;
        item.specifications = item_specifications(&input.specifications)?;
        self.check_material_name(&item)?;
        item.updated_at_ms = self.clock.now_unix_ms();
        match self.repo.update(&item) {
            Err(error) if is_duplicate(&error) => Err(self.duplicate(&item)),
            result => Ok(result.map(|()| to_dto(item))?),
        }
    }

    fn check_material_name(&self, item: &Item) -> Result<(), InventoryError> {
        if self.repo.is_material_category(&item.category)?
            && let Some(existing) = self.repo.find_material(&item.name)?
            && existing.id != item.id
        {
            return Err(InventoryError::Duplicate {
                name: existing.name.as_str().to_owned(),
                category: existing.category.as_str().to_owned(),
            });
        }
        Ok(())
    }

    /// Deletes items with empty stock, keeping their movement history. Ids
    /// already gone are skipped. If any item has stock, no items are deleted.
    pub fn delete_items(&self, ids: &[String]) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            let repo = &self.repo;
            for id in ids {
                let id = item_id(id)?;
                if let Some(item) = repo.find(id)? {
                    if item.stock_on_hand > 0 {
                        return Err(InventoryError::ItemInStock {
                            name: item.name.as_str().to_owned(),
                        });
                    }
                    if repo.has_allocations(id)? {
                        return Err(InventoryError::MaterialAllocated {
                            name: item.name.as_str().to_owned(),
                        });
                    }
                }
                repo.delete(id)?;
            }
            Ok(())
        })
    }

    /// Records a receipt or issue and its resulting balance as one transaction.
    pub fn record_stock_movement(
        &self,
        id: &str,
        input: StockMovementInput,
    ) -> Result<(), InventoryError> {
        let item_id = item_id(id)?;
        if input.quantity == 0 {
            return Err(InventoryError::InvalidStockQuantity);
        }
        let note = input.note.trim();
        if note.chars().count() > STOCK_NOTE_MAX {
            return Err(DomainError::TooLong {
                field: "note",
                max: STOCK_NOTE_MAX,
            }
            .into());
        }

        self.repo.atomically(|| {
            let repo = &self.repo;
            let item = repo.find(item_id)?.ok_or_else(|| not_found(id))?;
            let quantity = i64::from(input.quantity);
            let delta = match input.direction {
                StockDirection::In => quantity,
                StockDirection::Out => -quantity,
            };
            change_stock(repo, &item, delta, note, self.clock.now_unix_ms())?;
            Ok(())
        })
    }

    /// Keeps the wristband's material allocation in step with its material
    /// and quantity, all or nothing (inside the transaction that saves the
    /// wristband). Existing quantities with no allocation predate stock
    /// tracking or came with an import.
    pub fn sync_wristband_stock(
        &self,
        id: &str,
        before: Option<(&str, u32)>,
        after: (&str, u32),
        note: &str,
    ) -> Result<(), InventoryError> {
        self.repo
            .atomically(|| self.sync_allocation(id, before, after, note))
    }

    fn sync_allocation(
        &self,
        id: &str,
        before: Option<(&str, u32)>,
        after: (&str, u32),
        note: &str,
    ) -> Result<(), InventoryError> {
        let (material, quantity) = after;
        let old_quantity = before.map_or(0, |(_, quantity)| quantity);
        let same_material =
            before.is_some_and(|(old, _)| old.to_lowercase() == material.to_lowercase());
        if same_material && quantity == old_quantity {
            return Ok(());
        }
        let repo = &self.repo;
        let allocation = repo.wristband_allocation(id)?;
        let allocated = allocation.as_ref().map_or(0, |(_, quantity)| *quantity);
        let item = if same_material {
            match &allocation {
                Some((item, _)) => item.clone(),
                None if quantity < old_quantity => return Ok(()),
                None => material_item(repo, material)?,
            }
        } else {
            material_item(repo, material)?
        };
        let same_item = same_material
            || allocation
                .as_ref()
                .is_some_and(|(old, _)| old.id == item.id);
        let now = self.clock.now_unix_ms();
        let next = if same_item {
            let delta = (i64::from(quantity) - i64::from(old_quantity)).max(-i64::from(allocated));
            if delta != 0 {
                change_stock(repo, &item, -delta, note, now)?;
            }
            (i64::from(allocated) + delta) as u32
        } else {
            if let Some((old, allocated)) = &allocation {
                change_stock(repo, old, i64::from(*allocated), note, now)?;
            }
            change_stock(repo, &item, -i64::from(quantity), note, now)?;
            quantity
        };
        repo.save_allocation(id, item.id, next)?;
        Ok(())
    }

    /// Ends the allocation of a wristband that is deleted (or replaced by a
    /// project import), inside the caller's transaction. The wristbands not
    /// yet printed go back to stock as an "in" movement; the `printed` rows
    /// (those of its last Generate) count as used. The allocation covers
    /// the last rows of the wristband's `quantity`: rows before it predate
    /// stock tracking or came with an import. Earlier movements remain.
    pub fn release_wristband_stock(
        &self,
        id: &str,
        quantity: u32,
        printed: u32,
        note: &str,
    ) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            let Some((item, allocated)) = self.repo.wristband_allocation(id)? else {
                return Ok(());
            };
            let untracked = quantity.saturating_sub(allocated);
            let used = printed.saturating_sub(untracked).min(allocated);
            let unprinted = allocated - used;
            if unprinted > 0 {
                change_stock(
                    &self.repo,
                    &item,
                    i64::from(unprinted),
                    note,
                    self.clock.now_unix_ms(),
                )?;
            }
            Ok(self.repo.forget_allocation(id)?)
        })
    }

    /// Every stock movement, in reverse recording order.
    pub fn list_stock_movements(&self) -> Result<Vec<StockMovementDto>, InventoryError> {
        Ok(self
            .repo
            .movements()?
            .into_iter()
            .map(movement_dto)
            .collect())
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

fn category_details(input: &CategoryDto) -> Result<(ItemCategory, String), InventoryError> {
    let category = ItemCategory::parse(&input.name)?;
    let description = bounded_text(&input.description, "description", 160)?;
    Ok((category, description))
}

fn validate_uom(raw: &str, current: Option<&str>) -> Result<String, InventoryError> {
    let uom = bounded_text(raw, "uom", 16)?;
    if !matches!(uom.as_str(), "pcs" | "sheet" | "roll" | "pack") && current != Some(uom.as_str()) {
        return Err(InventoryError::Invalid {
            field: "uom",
            message: Message::new("error.inventory.unsupportedUom"),
        });
    }
    Ok(uom)
}

fn item_specifications(raw: &str) -> Result<String, InventoryError> {
    if raw.trim().is_empty() {
        return Ok(String::new());
    }
    Ok(bounded_text(raw, "specifications", 240)?)
}

fn material_item(repo: &SqliteItems<'_>, name: &str) -> Result<Item, InventoryError> {
    let unknown = || InventoryError::UnknownMaterial {
        name: name.trim().to_owned(),
    };
    let parsed = ItemName::parse(name).map_err(|_| unknown())?;
    repo.find_material(&parsed)?.ok_or_else(unknown)
}

fn change_stock(
    repo: &SqliteItems<'_>,
    item: &Item,
    delta: i64,
    note: &str,
    now: i64,
) -> Result<(), InventoryError> {
    let balance = i64::from(item.stock_on_hand) + delta;
    if balance < 0 {
        return Err(InventoryError::InsufficientStock {
            available: item.stock_on_hand,
        });
    }
    let balance = u32::try_from(balance).map_err(|_| InventoryError::StockOverflow)?;
    Ok(repo.insert_movement(item, delta, balance, note, now)?)
}

fn item_id(id: &str) -> Result<ItemId, InventoryError> {
    id.parse().map_err(|_| not_found(id))
}

fn not_found(id: &str) -> InventoryError {
    InventoryError::NotFound { id: id.to_owned() }
}

fn to_dto(item: Item) -> ItemDto {
    ItemDto {
        specifications: item.specifications,
        uom: item.uom,
        id: item.id.to_string(),
        name: item.name.as_str().to_owned(),
        category: item.category.as_str().to_owned(),
        created_at_ms: item.created_at_ms as f64,
        updated_at_ms: item.updated_at_ms as f64,
        stock_on_hand: item.stock_on_hand,
    }
}

fn movement_dto(movement: StockMovement) -> StockMovementDto {
    StockMovementDto {
        id: movement.id.to_string(),
        item_name: movement.item_name,
        item_category: movement.item_category,
        direction: if movement.delta > 0 {
            StockDirection::In
        } else {
            StockDirection::Out
        },
        quantity: movement.delta.unsigned_abs() as u32,
        balance_after: movement.balance_after,
        note: movement.note,
        recorded_at_ms: movement.recorded_at_ms as f64,
    }
}
