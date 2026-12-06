//! Material stock that follows the wristbands: each wristband reserves the
//! sheets its next prints will use, and each Generate run consumes the
//! sheets it printed (the inventory ERP spec, removed from the tree in R-01; see git history).
//!
//! Wristband facts come from the studio directory, not from Studio's modules.

use kemxtri_inventory::{
    CategoryDto, Inventory, ItemDto, ItemInput, MATERIAL_CATEGORY, MaterialStockDto,
    StockMovementInput,
};
use kemxtri_kernel::{clock::Clock, message::Message};
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_production::sheets_to_reserve;
use serde::Serialize;

use super::{
    ledger::{self, Ctx},
    studio_directory,
};

pub fn record_movement(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    input: StockMovementInput,
) -> Result<(), CommandError> {
    let inventory = Inventory::new(tx, clock, audit);
    let item = inventory.get_item(id)?;
    let memo = format!("{} · {}", item.code, item.name);
    let moved = inventory.record_stock_movement(id, input)?;
    ledger::stock_moved(&Ctx::new(tx, clock, audit), &moved, &memo)
}

pub fn post_opname(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    let posted = Inventory::new(tx, clock, audit).post_opname(id)?;
    ledger::opname_posted(&Ctx::new(tx, clock, audit), id, &posted)
}

/// Brings `wristband_id`'s reservation in line with its material, quantity
/// and printed output, inside the caller's transaction.
pub fn sync_reservation(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_id: &str,
) -> Result<(), CommandError> {
    let wristband = studio_directory::wristband(tx, audit, wristband_id)?;
    let sheets = sheets_to_reserve(wristband.quantity, wristband.printed_last_row);
    Inventory::new(tx, clock, audit).reserve_sheets(wristband_id, &wristband.material, sheets)?;
    Ok(())
}

/// Ends `wristband_id`'s reservation (it is being deleted or replaced).
pub fn release_reservation(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_id: &str,
) -> Result<(), CommandError> {
    Inventory::new(tx, clock, audit).release_reservation(wristband_id)?;
    Ok(())
}

/// Rebuilds every reservation from the wristbands, inside the caller's
/// transaction; returns how many wristbands were checked.
pub fn rebuild_reservations(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
) -> Result<usize, CommandError> {
    Inventory::new(tx, clock, audit).clear_reservations()?;
    let wristbands = studio_directory::wristbands(tx, audit)?;
    for wristband in &wristbands {
        sync_reservation(tx, clock, audit, &wristband.id)?;
    }
    Ok(wristbands.len())
}

/// What the wristband form shows under Material and Quantity.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct WristbandMaterialDto {
    pub item_name: String,
    /// Sheets the next prints will use.
    pub needed: f64,
    /// Sheets on hand that no other wristband reserves.
    pub available: f64,
}

/// The sheets `quantity` wristbands of `material` need and how many are
/// free, for the wristband `wristband_id` (`None` while adding one).
/// `None` when the material isn't a sheet item of Material.
pub fn wristband_material(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    wristband_id: Option<&str>,
    material: &str,
    quantity: u32,
) -> Result<Option<WristbandMaterialDto>, CommandError> {
    let printed = match wristband_id {
        Some(id) => kemxtri_studio_directory::StudioDirectory::new(tx, audit)
            .wristband(id)?
            .and_then(|wristband| wristband.printed_last_row),
        None => None,
    };
    let stock = Inventory::new(tx, clock, audit).material_stock(material, wristband_id)?;
    Ok(stock.map(
        |MaterialStockDto {
             item_name,
             available,
             ..
         }| WristbandMaterialDto {
            item_name,
            needed: f64::from(sheets_to_reserve(quantity, printed)),
            available,
        },
    ))
}

/// How many wristbands name `material` (ignoring case).
fn wristbands_using(tx: &Tx<'_>, audit: &Audit, material: &str) -> Result<usize, CommandError> {
    let key = material.trim().to_lowercase();
    Ok(studio_directory::wristbands(tx, audit)?
        .iter()
        .filter(|wristband| wristband.material.trim().to_lowercase() == key)
        .count())
}

/// The unit wristband materials are followed in.
const SHEET_UOM: &str = "sheet";

/// Whether `category` is Material or one of its subcategories.
fn in_material(inventory: &Inventory<'_, '_>, category: &str) -> Result<bool, CommandError> {
    let key = category.trim().to_lowercase();
    let material = MATERIAL_CATEGORY.to_lowercase();
    Ok(key == material
        || inventory.list_categories()?.iter().any(|c| {
            c.name.to_lowercase() == key
                && c.parent.as_deref().map(str::to_lowercase) == Some(material.clone())
        }))
}

/// Refuses a change that would cut a sheet `item` off the wristbands that
/// name it (printed ones too: their reprints and new rows take its sheets).
/// Items in other units aren't followed by wristbands, so they may change.
fn ensure_unused(tx: &Tx<'_>, audit: &Audit, item: &ItemDto) -> Result<(), CommandError> {
    if item.uom != SHEET_UOM {
        return Ok(());
    }
    let count = wristbands_using(tx, audit, &item.name)?;
    if count == 0 {
        return Ok(());
    }
    Err(CommandError::conflict(
        "name",
        Message::new("error.inventory.itemInUse")
            .with("name", item.name.as_str())
            .with("count", count),
    ))
}

/// Adds an item; wristbands that already name it start reserving it.
pub fn add_item(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    input: ItemInput,
) -> Result<ItemDto, CommandError> {
    let item = Inventory::new(tx, clock, audit).add_item(input)?;
    rebuild_reservations(tx, clock, audit)?;
    Ok(item)
}

/// Saves an item. While wristbands name it, its name, unit and Material
/// membership stay; reservations follow any other change.
pub fn update_item(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    input: ItemInput,
) -> Result<ItemDto, CommandError> {
    let inventory = Inventory::new(tx, clock, audit);
    if let Some(current) = inventory.list_items()?.into_iter().find(|i| i.id == id) {
        let renamed = current.name.trim().to_lowercase() != input.name.trim().to_lowercase();
        let unit = current.uom != input.uom.trim();
        let leaves = in_material(&inventory, &current.category)?
            && !in_material(&inventory, &input.category)?;
        if renamed || unit || leaves {
            ensure_unused(tx, audit, &current)?;
        }
    }
    let item = inventory.update_item(id, input)?;
    rebuild_reservations(tx, clock, audit)?;
    Ok(item)
}

/// Saves a category. A subcategory of Material whose items wristbands name
/// stays in Material; reservations follow any other change.
pub fn update_category(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    name: &str,
    input: CategoryDto,
    expected_version: Option<f64>,
) -> Result<(), CommandError> {
    let inventory = Inventory::new(tx, clock, audit);
    let leaves = in_material(&inventory, name)?
        && input
            .parent
            .as_deref()
            .is_some_and(|parent| parent.trim().to_lowercase() != MATERIAL_CATEGORY.to_lowercase());
    if leaves {
        let key = name.trim().to_lowercase();
        for item in inventory
            .list_items()?
            .iter()
            .filter(|i| i.category.to_lowercase() == key)
        {
            ensure_unused(tx, audit, item)?;
        }
    }
    inventory.update_category(name, input, expected_version)?;
    rebuild_reservations(tx, clock, audit)?;
    Ok(())
}

/// Deletes items that are unused by wristbands and purchasing documents.
pub fn delete_items(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    // Lock first: the reference counts below then see every purchase order
    // that picked these items up (`get_item_for_use`) and committed meanwhile.
    Inventory::new(tx, clock, audit).lock_items(ids)?;
    super::purchasing::ensure_items_unused(tx, clock, audit, ids)?;
    let inventory = Inventory::new(tx, clock, audit);
    for item in inventory
        .list_items()?
        .iter()
        .filter(|i| ids.contains(&i.id))
    {
        ensure_unused(tx, audit, item)?;
    }
    inventory.delete_items(ids)?;
    Ok(())
}
