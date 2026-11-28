//! Material stock that follows the wristbands: each wristband reserves the
//! sheets its next prints will use, and each Generate run consumes the
//! sheets it printed (docs/superpowers/specs/2026-11-28-inventory-erp-design.md).

use kemxtri_dataset::Datasets;
use kemxtri_export::Exports;
use kemxtri_inventory::{Inventory, MaterialStockDto};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::SLOTS_PER_SHEET;
use kemxtri_projects::Projects;
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

use crate::error::CommandError;
use crate::state::AppState;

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
    Inventory::new(conn, &SystemClock).clear_reservations()?;
    let wristbands = Projects::new(conn, &SystemClock).list_wristbands(None)?;
    for wristband in &wristbands {
        sync_reservation(conn, &wristband.id)?;
    }
    tx.commit()?;
    Ok(wristbands.len())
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
