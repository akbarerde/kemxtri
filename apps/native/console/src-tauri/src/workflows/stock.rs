//! Material stock that follows the wristbands: each wristband reserves the
//! sheets its next prints will use, and each Generate run consumes the
//! sheets it printed (docs/superpowers/specs/2026-11-28-inventory-erp-design.md).

use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_inventory::{
    CategoryDto, Inventory, ItemDto, ItemInput, MATERIAL_CATEGORY, MaterialStockDto,
    StockMovementInput,
};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_merge::SLOTS_PER_SHEET;
use kemxtri_projects::Projects;
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use crate::error::CommandError;
use crate::state::AppState;

use super::ledger;

pub fn record_movement(
    state: &AppState,
    id: &str,
    input: StockMovementInput,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let inventory = Inventory::new(&tx, &SystemClock);
    let item = inventory.get_item(id)?;
    let memo = format!("{} · {}", item.code, item.name);
    let moved = inventory.record_stock_movement(id, input)?;
    ledger::stock_moved(&tx, &moved, &memo)?;
    tx.commit()?;
    Ok(())
}

pub fn post_opname(state: &AppState, id: &str) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let posted = Inventory::new(&tx, &SystemClock).post_opname(id)?;
    ledger::opname_posted(&tx, id, &posted)?;
    tx.commit()?;
    Ok(())
}

/// The sheets still to print for `quantity` wristbands. `printed_last_row`
/// is the last row of the printed output while the wristband stays locked
/// after a Generate (`None` otherwise): new rows always start a new sheet,
/// and without a printed output the next run prints every row.
pub(crate) fn sheets_to_reserve(quantity: u32, printed_last_row: Option<u32>) -> u32 {
    quantity
        .saturating_sub(printed_last_row.unwrap_or(0))
        .div_ceil(SLOTS_PER_SHEET)
}

/// The last printed row of `wristband_id`, read exactly as Generate's plan
/// reads it: what was printed holds only while the wristband stays locked.
fn printed_last_row(conn: &Connection, wristband_id: &str) -> Result<Option<u32>, CommandError> {
    if !Datasets::new(conn, &SystemClock).is_export_locked(wristband_id)? {
        return Ok(None);
    }
    Ok(Exports::new(conn, &SystemClock)
        .last_printed(wristband_id)?
        .map(|run| run.last_row))
}

/// Brings `wristband_id`'s reservation in line with its material, quantity
/// and printed output, inside the caller's transaction.
pub(crate) fn sync_reservation(conn: &Connection, wristband_id: &str) -> Result<(), CommandError> {
    let wristband = Projects::new(conn, &SystemClock).get_wristband(wristband_id)?;
    let sheets = sheets_to_reserve(wristband.quantity, printed_last_row(conn, wristband_id)?);
    Inventory::new(conn, &SystemClock).reserve_sheets(wristband_id, &wristband.material, sheets)?;
    Ok(())
}

/// Ends `wristband_id`'s reservation (it is being deleted or replaced).
pub(crate) fn release_reservation(
    conn: &Connection,
    wristband_id: &str,
) -> Result<(), CommandError> {
    Inventory::new(conn, &SystemClock).release_reservation(wristband_id)?;
    Ok(())
}

/// Rebuilds every reservation from the wristbands, in one transaction.
/// Runs at startup and on a restored backup; returns how many wristbands
/// were checked.
pub fn rebuild_reservations(conn: &Connection) -> Result<usize, CommandError> {
    let tx = conn.unchecked_transaction()?;
    rebuild_in(conn)?;
    tx.commit()?;
    Ok(Projects::new(conn, &SystemClock)
        .list_wristbands(None)?
        .len())
}

/// What the wristband form shows under Material and Quantity.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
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
    state: &AppState,
    wristband_id: Option<&str>,
    material: &str,
    quantity: u32,
) -> Result<Option<WristbandMaterialDto>, CommandError> {
    let conn = state.lock_db()?;
    let printed = match wristband_id {
        Some(id) => printed_last_row(&conn, id)?,
        None => None,
    };
    let stock = Inventory::new(&conn, &SystemClock).material_stock(material, wristband_id)?;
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
fn wristbands_using(conn: &Connection, material: &str) -> Result<usize, CommandError> {
    let key = material.trim().to_lowercase();
    Ok(Projects::new(conn, &SystemClock)
        .list_wristbands(None)?
        .iter()
        .filter(|wristband| wristband.material.trim().to_lowercase() == key)
        .count())
}

/// The unit wristband materials are followed in.
const SHEET_UOM: &str = "sheet";

/// Whether `category` is Material or one of its subcategories.
fn in_material(inventory: &Inventory<'_>, category: &str) -> Result<bool, CommandError> {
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
fn ensure_unused(conn: &Connection, item: &ItemDto) -> Result<(), CommandError> {
    if item.uom != SHEET_UOM {
        return Ok(());
    }
    let count = wristbands_using(conn, &item.name)?;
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

/// Brings every reservation in line with the items, inside the caller's
/// transaction.
fn rebuild_in(conn: &Connection) -> Result<(), CommandError> {
    Inventory::new(conn, &SystemClock).clear_reservations()?;
    for wristband in Projects::new(conn, &SystemClock).list_wristbands(None)? {
        sync_reservation(conn, &wristband.id)?;
    }
    Ok(())
}

/// Adds an item; wristbands that already name it start reserving it.
pub fn add_item(state: &AppState, input: ItemInput) -> Result<ItemDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let item = Inventory::new(&conn, &SystemClock).add_item(input)?;
    rebuild_in(&conn)?;
    tx.commit()?;
    Ok(item)
}

/// Saves an item. While wristbands name it, its name, unit and Material
/// membership stay; reservations follow any other change.
pub fn update_item(state: &AppState, id: &str, input: ItemInput) -> Result<ItemDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let inventory = Inventory::new(&conn, &SystemClock);
    if let Some(current) = inventory.list_items()?.into_iter().find(|i| i.id == id) {
        let renamed = current.name.trim().to_lowercase() != input.name.trim().to_lowercase();
        let unit = current.uom != input.uom.trim();
        let leaves = in_material(&inventory, &current.category)?
            && !in_material(&inventory, &input.category)?;
        if renamed || unit || leaves {
            ensure_unused(&conn, &current)?;
        }
    }
    let item = inventory.update_item(id, input)?;
    rebuild_in(&conn)?;
    tx.commit()?;
    Ok(item)
}

/// Saves a category. A subcategory of Material whose items wristbands name
/// stays in Material; reservations follow any other change.
pub fn update_category(
    state: &AppState,
    name: &str,
    input: CategoryDto,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let inventory = Inventory::new(&conn, &SystemClock);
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
            ensure_unused(&conn, item)?;
        }
    }
    inventory.update_category(name, input)?;
    rebuild_in(&conn)?;
    tx.commit()?;
    Ok(())
}

/// Deletes items that are unused by wristbands and purchasing documents.
pub fn delete_items(state: &AppState, ids: &[String]) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    super::purchasing::ensure_items_unused(&tx, ids)?;
    let inventory = Inventory::new(&conn, &SystemClock);
    for item in inventory
        .list_items()?
        .iter()
        .filter(|i| ids.contains(&i.id))
    {
        ensure_unused(&conn, item)?;
    }
    inventory.delete_items(ids)?;
    tx.commit()?;
    Ok(())
}
