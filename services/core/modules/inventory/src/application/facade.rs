//! The public use cases of the inventory module.

use kemxtri_kernel::clock::Clock;
use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Audit, Tx, expected_version};

use super::dto::{
    CategoryDto, ItemDto, ItemInput, MaterialStockDto, MovementKindDto, StockDirection,
    StockMovementDto, StockMovementInput,
};
use super::error::InventoryError;
use crate::domain::{
    DomainError, Item, ItemCategory, ItemCode, ItemId, ItemName, MATERIAL_CATEGORY, MAX_UNITS,
    Money, MovementKind, Qty, SHEET_UOM, STOCK_NOTE_MAX, STOCK_REFERENCE_MAX, SUPPORTED_UOMS,
    StockMovement, bounded_text, uom_allows_decimals,
};
use crate::infrastructure::postgres::{NewMovement, PgItems, Saved, StoreError, is_duplicate};

/// Inventory use cases over one PostgreSQL transaction.
pub struct Inventory<'a, 'b> {
    pub(super) repo: PgItems<'a, 'b>,
    pub(super) clock: &'a dyn Clock,
}

/// How a movement is valued.
#[derive(Clone, Copy)]
pub(super) enum Pricing {
    /// A receipt at its unit cost.
    AtCost(Money),
    /// At the item's moving-average cost (issues, found stock).
    AtAverage,
    /// Stock moved at an exact total value, in either direction.
    Value(Money),
}

/// Sheets a Generate run took, so they can come back if its files never
/// appear (see [`Inventory::return_sheets`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetsTaken {
    item_id: ItemId,
    movement_id: String,
    sheets: u32,
    value: Money,
    reference: String,
}

impl SheetsTaken {
    pub fn movement_id(&self) -> &str {
        &self.movement_id
    }

    pub fn value_sen(&self) -> i64 {
        self.value.0
    }

    pub fn item_id(&self) -> String {
        self.item_id.to_string()
    }

    pub fn sheets(&self) -> u32 {
        self.sheets
    }

    pub fn reference(&self) -> &str {
        &self.reference
    }

    /// Rebuilds what a stored run took (see [`Inventory::return_sheets`]);
    /// `None` when `item_id` is not an item id.
    pub fn from_parts(
        item_id: &str,
        movement_id: String,
        sheets: u32,
        value_sen: i64,
        reference: String,
    ) -> Option<Self> {
        Some(Self {
            item_id: item_id.parse().ok()?,
            movement_id,
            sheets,
            value: Money(value_sen),
            reference,
        })
    }
}

pub(super) struct Moved {
    pub(super) id: String,
    pub(super) value: Money,
}

pub struct MovementPosted {
    pub id: String,
    pub kind: MovementKindDto,
    /// Positive for additions and negative for issues.
    pub value_sen: i64,
}

/// Where a movement comes from, besides its kind.
pub(super) struct Source<'s> {
    pub(super) reference: &'s str,
    pub(super) ref_kind: Option<&'s str>,
    pub(super) ref_id: Option<&'s str>,
    pub(super) note: &'s str,
}

impl<'a, 'b> Inventory<'a, 'b> {
    /// The facade over `tx` (schema from [`crate::migrations`]); writes
    /// record `audit` as who changed them.
    pub fn new(tx: &'a Tx<'b>, clock: &'a dyn Clock, audit: &'a Audit) -> Self {
        Self {
            repo: PgItems::new(tx, audit),
            clock,
        }
    }

    /// Every item, by category then name, ignoring case.
    pub fn list_items(&self) -> Result<Vec<ItemDto>, InventoryError> {
        Ok(self.repo.all()?.into_iter().map(to_dto).collect())
    }

    pub fn get_item(&self, id: &str) -> Result<ItemDto, InventoryError> {
        self.repo
            .find(item_id(id)?)?
            .map(to_dto)
            .ok_or_else(|| not_found(id))
    }

    /// `get_item` for a document that is about to refer to the item: the row
    /// stays share-locked until commit, so a delete can't slip in between.
    pub fn get_item_for_use(&self, id: &str) -> Result<ItemDto, InventoryError> {
        self.repo
            .find_shared(item_id(id)?)?
            .map(to_dto)
            .ok_or_else(|| not_found(id))
    }

    /// Locks the items about to be deleted, before their references are counted.
    pub fn lock_items(&self, ids: &[String]) -> Result<(), InventoryError> {
        Ok(self.repo.lock_items(ids)?)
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

    /// `expected` is the version the editor loaded; `None` skips the check.
    pub fn update_category(
        &self,
        name: &str,
        input: CategoryDto,
        expected: Option<f64>,
    ) -> Result<(), InventoryError> {
        let (category, description) = category_details(&input)?;
        self.repo.atomically(|| {
            let repo = &self.repo;
            let previous = ItemCategory::parse(name)?;
            let (stored, version) = repo
                .category_locked(&previous)?
                .ok_or(InventoryError::UnknownCategory)?;
            if expected_version(expected).is_some_and(|expected| expected != version) {
                return Err(InventoryError::VersionConflict);
            }
            if stored == MATERIAL_CATEGORY && category.as_str() != MATERIAL_CATEGORY {
                return Err(InventoryError::ReservedCategory);
            }
            let parent_key = input
                .parent
                .as_deref()
                .map(ItemCategory::parse)
                .transpose()?
                .map(|parent| parent.key());
            let material_key = MATERIAL_CATEGORY.to_lowercase();
            // Wristbands find their material by its Material membership.
            if let Some(key) = &parent_key
                && key != &material_key
                && repo.is_material_category(&previous)?
            {
                let wristbands = repo.category_reservations(&previous)?;
                if wristbands > 0 {
                    return Err(InventoryError::ItemReserved {
                        name: stored,
                        wristbands,
                    });
                }
            }
            if let Some(key) = &parent_key {
                if repo.is_root_category(&previous.key())? || !repo.is_root_category(key)? {
                    return Err(InventoryError::InvalidParentCategory);
                }
                if key == &material_key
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
                let Some((stored, _)) = repo.category(&category)? else {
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
        let (name, _) = self
            .repo
            .category(&category)?
            .ok_or(InventoryError::UnknownCategory)?;
        Ok(ItemCategory::parse(&name)?)
    }

    /// The code the Add dialog proposes: `ITM-` and the number after the
    /// highest `ITM-` code, four digits at least.
    pub fn next_item_code(&self) -> Result<String, InventoryError> {
        let highest = self
            .repo
            .codes()?
            .iter()
            .filter_map(|code| {
                code.get(..4)
                    .filter(|prefix| prefix.eq_ignore_ascii_case("ITM-"))
                    .and_then(|_| code[4..].parse::<u32>().ok())
            })
            .max()
            .unwrap_or(0);
        Ok(format!("ITM-{:04}", highest.saturating_add(1)))
    }

    pub fn add_item(&self, input: ItemInput) -> Result<ItemDto, InventoryError> {
        let now = self.clock.now_unix_ms();
        let uom = validate_uom(&input.uom, None)?;
        let item = Item {
            specifications: item_specifications(&input.specifications)?,
            min_stock: Qty::from_units(input.min_stock, uom_allows_decimals(&uom), "minStock")?,
            uom,
            id: ItemId::new(),
            code: ItemCode::parse(&input.code)?,
            name: ItemName::parse(&input.name)?,
            category: self.existing_category(&input.category)?,
            created_at_ms: now,
            updated_at_ms: now,
            on_hand: Qty::default(),
            value: Money::default(),
            reserved: Qty::default(),
            version: 1,
        };
        self.check_code(&item)?;
        self.check_material_name(&item)?;
        // A savepoint, so a clash leaves the transaction usable for the lookup.
        match self
            .repo
            .atomically::<_, StoreError>(|| self.repo.insert(&item))
        {
            Err(error) if is_duplicate(&error) => Err(self.duplicate(&item)),
            result => Ok(result.map(|()| to_dto(item))?),
        }
    }

    pub fn update_item(&self, id: &str, input: ItemInput) -> Result<ItemDto, InventoryError> {
        let code = ItemCode::parse(&input.code)?;
        let name = ItemName::parse(&input.name)?;
        let category = self.existing_category(&input.category)?;
        let mut item = self
            .repo
            .find_locked(item_id(id)?)?
            .ok_or_else(|| not_found(id))?;
        let uom = validate_uom(&input.uom, Some(&item.uom))?;
        let wristbands = self.repo.reservations_of(item.id)?;
        // Wristbands refer to their material by name, as a sheet item of
        // Material: while any reserve it, those stay.
        if wristbands > 0
            && (name.key() != item.name.key()
                || !self.repo.is_material_category(&category)?
                || uom != item.uom)
        {
            return Err(InventoryError::ItemReserved {
                name: item.name.as_str().to_owned(),
                wristbands,
            });
        }
        item.min_stock = Qty::from_units(input.min_stock, uom_allows_decimals(&uom), "minStock")?;
        item.code = code;
        item.name = name;
        item.category = category;
        item.uom = uom;
        item.specifications = item_specifications(&input.specifications)?;
        self.check_code(&item)?;
        self.check_material_name(&item)?;
        item.updated_at_ms = self.clock.now_unix_ms();
        let expected = expected_version(input.expected_version);
        match self
            .repo
            .atomically::<_, StoreError>(|| self.repo.update(&item, expected))
        {
            Err(error) if is_duplicate(&error) => Err(self.duplicate(&item)),
            Ok(Saved::Stale) => Err(InventoryError::VersionConflict),
            Ok(Saved::Done) => {
                item.version += 1;
                Ok(to_dto(item))
            }
            Err(error) => Err(error.into()),
        }
    }

    fn check_code(&self, item: &Item) -> Result<(), InventoryError> {
        if self.repo.code_taken(&item.code, item.id)? {
            return Err(InventoryError::DuplicateCode {
                code: item.code.as_str().to_owned(),
            });
        }
        Ok(())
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

    /// Deletes items with empty stock and no reservations, keeping their
    /// movement history. Ids already gone are skipped. If any item can't
    /// go, no items are deleted.
    pub fn delete_items(&self, ids: &[String]) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            let repo = &self.repo;
            for id in ids {
                let id = item_id(id)?;
                if let Some(item) = repo.find_locked(id)? {
                    if item.on_hand.0 > 0 {
                        return Err(InventoryError::ItemInStock {
                            name: item.name.as_str().to_owned(),
                        });
                    }
                    let wristbands = repo.reservations_of(id)?;
                    if wristbands > 0 {
                        return Err(InventoryError::ItemReserved {
                            name: item.name.as_str().to_owned(),
                            wristbands,
                        });
                    }
                }
                repo.delete(id)?;
            }
            Ok(())
        })
    }

    /// Records a manual Stock in (at its unit cost) or Stock out.
    pub fn record_stock_movement(
        &self,
        id: &str,
        input: StockMovementInput,
    ) -> Result<MovementPosted, InventoryError> {
        let item_id = item_id(id)?;
        let note = optional_text(&input.note, "note", STOCK_NOTE_MAX)?;
        let reference = optional_text(&input.reference, "reference", STOCK_REFERENCE_MAX)?;
        self.repo.atomically(|| {
            let item = self
                .repo
                .find_locked(item_id)?
                .ok_or_else(|| not_found(id))?;
            let qty = Qty::from_units(input.quantity, uom_allows_decimals(&item.uom), "quantity")?;
            if qty.0 == 0 {
                return Err(InventoryError::InvalidStockQuantity);
            }
            let source = Source {
                reference: &reference,
                ref_kind: None,
                ref_id: None,
                note: &note,
            };
            let (kind, delta, pricing) = match input.direction {
                StockDirection::In => (
                    MovementKind::In,
                    qty.0,
                    Pricing::AtCost(Money::from_rupiah(input.unit_cost, "unitCost")?),
                ),
                StockDirection::Out => (MovementKind::Out, -qty.0, Pricing::AtAverage),
            };
            let moved = self.move_stock(&item, kind, delta, pricing, &source)?;
            Ok(MovementPosted {
                id: moved.id,
                kind: dto_kind(kind),
                value_sen: moved.value.0,
            })
        })
    }

    /// Receives a purchase at exactly `value_sen` (its net line amount,
    /// excluding tax), so stock value always equals what was ordered.
    pub fn receive_stock(
        &self,
        item_id: &str,
        quantity: f64,
        value_sen: i64,
        reference: &str,
        ref_id: &str,
    ) -> Result<(), InventoryError> {
        if value_sen < 0 {
            return Err(DomainError::Money { field: "unitCost" }.into());
        }
        self.move_received_stock(item_id, quantity, true, Money(value_sen), reference, ref_id)
    }

    /// Reverses a purchase at the total value originally received.
    pub fn return_received_stock(
        &self,
        item_id: &str,
        quantity: f64,
        value_sen: i64,
        reference: &str,
        ref_id: &str,
    ) -> Result<(), InventoryError> {
        if value_sen < 0 {
            return Err(InventoryError::ReceiptValueMismatch);
        }
        self.move_received_stock(
            item_id,
            quantity,
            false,
            Money(value_sen),
            reference,
            ref_id,
        )
    }

    fn move_received_stock(
        &self,
        id: &str,
        quantity: f64,
        receive: bool,
        value: Money,
        reference: &str,
        ref_id: &str,
    ) -> Result<(), InventoryError> {
        let item_id = item_id(id)?;
        let reference = optional_text(reference, "reference", STOCK_REFERENCE_MAX)?;
        self.repo.atomically(|| {
            let item = self
                .repo
                .find_locked(item_id)?
                .ok_or_else(|| not_found(id))?;
            let Qty(qty) = Qty::from_units(quantity, uom_allows_decimals(&item.uom), "quantity")?;
            if qty == 0 {
                return Err(InventoryError::InvalidStockQuantity);
            }
            let (kind, delta) = if receive {
                (MovementKind::In, qty)
            } else {
                (MovementKind::Out, -qty)
            };
            self.move_stock(
                &item,
                kind,
                delta,
                Pricing::Value(value),
                &Source {
                    reference: &reference,
                    ref_kind: Some("goods_receipt"),
                    ref_id: Some(ref_id),
                    note: "",
                },
            )
            .map(drop)
        })
    }

    /// Records a movement of `delta` thousandths and its value (moving
    /// average): receipts at `unit_cost` (else the average cost), issues
    /// at the average cost, and an item that runs out keeps no value.
    pub(super) fn move_stock(
        &self,
        item: &Item,
        kind: MovementKind,
        delta: i64,
        pricing: Pricing,
        source: &Source<'_>,
    ) -> Result<Moved, InventoryError> {
        let on_hand = item.on_hand.0;
        let balance = on_hand + delta;
        if balance < 0 {
            return Err(InventoryError::InsufficientStock {
                available: item.on_hand.units(),
            });
        }
        if balance > MAX_UNITS * 1000 {
            return Err(InventoryError::StockOverflow);
        }
        let avg_sen = item.avg_cost_sen();
        let value = item.value.0;
        let value_delta = if let Pricing::Value(exact) = pricing
            && delta < 0
        {
            // A reversal must preserve both the receipt's value and Inventory's balance invariants.
            if exact.0 > value || (balance == 0 && exact.0 != value) {
                return Err(InventoryError::ReceiptValueMismatch);
            }
            -exact.0
        } else if balance == 0 {
            -value
        } else if delta > 0 {
            match pricing {
                Pricing::AtCost(cost) => i64::try_from(mul_div_wide(delta, cost.0, 1000))
                    .map_err(|_| InventoryError::StockOverflow)?,
                Pricing::Value(returned) => returned.0,
                // Found stock is valued at what the item costs on average.
                Pricing::AtAverage if on_hand > 0 => mul_div(delta, value, on_hand),
                Pricing::AtAverage => 0,
            }
        } else {
            -mul_div(-delta, value, on_hand)
        };
        let cost = match pricing {
            Pricing::AtCost(cost) => cost,
            Pricing::Value(returned) => Money(mul_div(returned.0, 1000, delta.abs())),
            Pricing::AtAverage => Money(avg_sen.round() as i64),
        };
        let value_after = value
            .checked_add(value_delta)
            .ok_or(InventoryError::StockOverflow)?
            .max(0);
        let value = Money(value_after - value);
        let id = self.repo.insert_movement(
            item,
            &NewMovement {
                kind,
                qty: Qty(delta),
                balance_after: Qty(balance),
                unit_cost: cost,
                value,
                value_after: Money(value_after),
                reference: source.reference,
                ref_kind: source.ref_kind,
                ref_id: source.ref_id,
                note: source.note,
                recorded_at_ms: self.clock.now_unix_ms(),
            },
        )?;
        Ok(Moved {
            id: id.to_string(),
            value,
        })
    }

    /// Every stock movement, in reverse recording order.
    pub fn list_stock_movements(&self) -> Result<Vec<StockMovementDto>, InventoryError> {
        Ok(self
            .repo
            .movements(None)?
            .into_iter()
            .map(movement_dto)
            .collect())
    }

    pub fn movements_between(
        &self,
        from_ms: i64,
        to_ms: i64,
    ) -> Result<Vec<StockMovementDto>, InventoryError> {
        Ok(self
            .repo
            .movements(Some((from_ms, to_ms)))?
            .into_iter()
            .map(movement_dto)
            .collect())
    }

    pub fn stock_value_sen(&self) -> Result<i64, InventoryError> {
        Ok(self.repo.stock_value_sen()?)
    }

    // --- Wristband materials (sheets) -------------------------------------

    /// The Material item named `material` when it is stocked in sheets.
    fn sheet_material(&self, material: &str, lock: bool) -> Result<Option<Item>, InventoryError> {
        let Ok(name) = ItemName::parse(material) else {
            return Ok(None);
        };
        let item = if lock {
            self.repo.find_material_locked(&name)?
        } else {
            self.repo.find_material(&name)?
        };
        Ok(item.filter(|item| item.uom == SHEET_UOM))
    }

    /// The stock of `material` as a wristband sees it: `available` counts
    /// every reservation but `excluding_wristband`'s own. `None` unless the
    /// material is a Material item stocked in sheets.
    pub fn material_stock(
        &self,
        material: &str,
        excluding_wristband: Option<&str>,
    ) -> Result<Option<MaterialStockDto>, InventoryError> {
        let Some(item) = self.sheet_material(material, false)? else {
            return Ok(None);
        };
        let own = match excluding_wristband {
            Some(id) => self.repo.reservation(id, item.id)?,
            None => Qty::default(),
        };
        Ok(Some(MaterialStockDto {
            item_name: item.name.as_str().to_owned(),
            on_hand: item.on_hand.units(),
            available: Qty(item.on_hand.0 - item.reserved.0 + own.0).units(),
        }))
    }

    /// Sets the sheets `wristband_id` reserves of `material`; none when
    /// `sheets` is 0 or the material isn't a sheet item of Material.
    pub fn reserve_sheets(
        &self,
        wristband_id: &str,
        material: &str,
        sheets: u32,
    ) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            match self.sheet_material(material, false)? {
                Some(item) if sheets > 0 => {
                    self.repo
                        .reserve(wristband_id, item.id, Qty::sheets(sheets))?
                }
                _ => self.repo.unreserve(wristband_id)?,
            }
            Ok(())
        })
    }

    /// The sheets `wristband_id` reserves of `material`: `None` when the
    /// material isn't a Material item stocked in sheets (nothing is followed,
    /// so nothing limits printing).
    pub fn reserved_sheets(
        &self,
        wristband_id: &str,
        material: &str,
    ) -> Result<Option<u32>, InventoryError> {
        let Some(item) = self.sheet_material(material, false)? else {
            return Ok(None);
        };
        Ok(Some(
            (self.repo.reservation(wristband_id, item.id)?.0 / 1000) as u32,
        ))
    }

    /// Ends `wristband_id`'s reservation (it is deleted or replaced).
    pub fn release_reservation(&self, wristband_id: &str) -> Result<(), InventoryError> {
        Ok(self.repo.unreserve(wristband_id)?)
    }

    /// Forgets every reservation, before they are rebuilt from the
    /// wristbands.
    pub fn clear_reservations(&self) -> Result<(), InventoryError> {
        Ok(self.repo.clear_reservations()?)
    }

    /// Fails with [`InventoryError::ShortStock`] when fewer than `sheets`
    /// of `material` are on hand. Nothing to check for other materials.
    pub fn check_sheets(&self, material: &str, sheets: u32) -> Result<(), InventoryError> {
        match self.sheet_material(material, false)? {
            Some(item) => short_stock(&item, sheets),
            None => Ok(()),
        }
    }

    /// Takes the `sheets` a Generate run of `wristband_id` printed from
    /// `material`, as a Production movement; what it took, or `None` for
    /// other materials (nothing to take).
    pub fn consume_sheets(
        &self,
        material: &str,
        sheets: u32,
        reference: &str,
        wristband_id: &str,
    ) -> Result<Option<SheetsTaken>, InventoryError> {
        self.repo.atomically(|| {
            let Some(item) = self.sheet_material(material, true)? else {
                return Ok(None);
            };
            if sheets == 0 {
                return Ok(None);
            }
            short_stock(&item, sheets)?;
            let reference: String = reference.chars().take(STOCK_REFERENCE_MAX).collect();
            let moved = self.move_stock(
                &item,
                MovementKind::Production,
                -Qty::sheets(sheets).0,
                Pricing::AtAverage,
                &Source {
                    reference: &reference,
                    ref_kind: Some("wristband"),
                    ref_id: Some(wristband_id),
                    note: "",
                },
            )?;
            Ok(Some(SheetsTaken {
                item_id: item.id,
                movement_id: moved.id,
                sheets,
                value: Money(-moved.value.0),
                reference,
            }))
        })
    }

    /// Puts back sheets [`Self::consume_sheets`] took, at the value they
    /// left with: the run's files never appeared, so nothing was printed.
    pub fn return_sheets(
        &self,
        taken: &SheetsTaken,
        wristband_id: &str,
    ) -> Result<(), InventoryError> {
        self.repo.atomically(|| {
            let item = self
                .repo
                .find_locked(taken.item_id)?
                .ok_or_else(|| not_found(&taken.item_id.to_string()))?;
            self.move_stock(
                &item,
                MovementKind::Production,
                Qty::sheets(taken.sheets).0,
                Pricing::Value(taken.value),
                &Source {
                    reference: &taken.reference,
                    ref_kind: Some("wristband"),
                    ref_id: Some(wristband_id),
                    note: "",
                },
            )
            .map(drop)
        })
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

fn short_stock(item: &Item, sheets: u32) -> Result<(), InventoryError> {
    if item.on_hand < Qty::sheets(sheets) {
        return Err(InventoryError::ShortStock {
            name: item.name.as_str().to_owned(),
            needed: f64::from(sheets),
            on_hand: item.on_hand.units(),
        });
    }
    Ok(())
}

/// `a × b / c`, rounded half away from zero, without overflow.
fn mul_div(a: i64, b: i64, c: i64) -> i64 {
    let rounded = mul_div_wide(a, b, c);
    i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX })
}

fn mul_div_wide(a: i64, b: i64, c: i64) -> i128 {
    let product = i128::from(a) * i128::from(b);
    let c = i128::from(c);
    let half = c / 2;
    if product >= 0 {
        (product + half) / c
    } else {
        (product - half) / c
    }
}

fn category_details(input: &CategoryDto) -> Result<(ItemCategory, String), InventoryError> {
    let category = ItemCategory::parse(&input.name)?;
    let description = bounded_text(&input.description, "description", 160)?;
    Ok((category, description))
}

fn validate_uom(raw: &str, current: Option<&str>) -> Result<String, InventoryError> {
    let uom = bounded_text(raw, "uom", 16)?;
    if !SUPPORTED_UOMS.contains(&uom.as_str()) && current != Some(uom.as_str()) {
        return Err(InventoryError::Invalid {
            field: "uom",
            message: Message::new("error.inventory.unsupportedUom"),
        });
    }
    Ok(uom)
}

fn item_specifications(raw: &str) -> Result<String, InventoryError> {
    optional_text(raw, "specifications", 240)
}

/// Trimmed text, empty allowed, at most `max` characters.
pub(super) fn optional_text(
    raw: &str,
    field: &'static str,
    max: usize,
) -> Result<String, InventoryError> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(DomainError::TooLong { field, max }.into());
    }
    Ok(value.to_owned())
}

pub(super) fn item_id(id: &str) -> Result<ItemId, InventoryError> {
    id.parse().map_err(|_| not_found(id))
}

pub(super) fn not_found(id: &str) -> InventoryError {
    InventoryError::NotFound { id: id.to_owned() }
}

fn to_dto(item: Item) -> ItemDto {
    ItemDto {
        avg_cost: item.avg_cost_sen() / 100.0,
        stock_value: item.value.rupiah(),
        version: item.version as f64,
        available: Qty(item.on_hand.0 - item.reserved.0).units(),
        on_hand: item.on_hand.units(),
        reserved: item.reserved.units(),
        min_stock: item.min_stock.units(),
        specifications: item.specifications,
        uom: item.uom,
        id: item.id.to_string(),
        code: item.code.as_str().to_owned(),
        name: item.name.as_str().to_owned(),
        category: item.category.as_str().to_owned(),
        created_at_ms: item.created_at_ms as f64,
        updated_at_ms: item.updated_at_ms as f64,
    }
}

fn dto_kind(kind: MovementKind) -> MovementKindDto {
    match kind {
        MovementKind::In => MovementKindDto::In,
        MovementKind::Out => MovementKindDto::Out,
        MovementKind::Opname => MovementKindDto::Opname,
        MovementKind::Production => MovementKindDto::Production,
    }
}

fn movement_dto(movement: StockMovement) -> StockMovementDto {
    StockMovementDto {
        id: movement.id.to_string(),
        item_code: movement.item_code,
        item_name: movement.item_name,
        item_category: movement.item_category,
        kind: dto_kind(movement.kind),
        quantity: movement.qty.units(),
        balance_after: movement.balance_after.units(),
        unit_cost: movement.unit_cost.rupiah(),
        value: movement.value.rupiah(),
        reference: movement.reference,
        note: movement.note,
        recorded_at_ms: movement.recorded_at_ms as f64,
    }
}
