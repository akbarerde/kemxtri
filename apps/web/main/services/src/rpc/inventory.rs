//! Warehouse inventory commands.

use kemxtri_inventory::{
    CategoryDto, Inventory, ItemDto, OpnameDto, OpnameSummaryDto, StockMovementDto,
};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

use super::{
    Actor, AddInventoryCategoryArgs, AddInventoryItemArgs, CreateInventoryOpnameArgs,
    DeleteInventoryCategoriesArgs, DeleteInventoryItemsArgs, DeleteInventoryOpnameArgs,
    GetInventoryOpnameArgs, ListInventoryCategoriesArgs, ListInventoryItemsArgs,
    ListInventoryOpnamesArgs, ListInventoryStockMovementsArgs, NextInventoryItemCodeArgs,
    PostInventoryOpnameArgs, RecordInventoryStockMovementArgs, SaveInventoryOpnameArgs,
    UpdateInventoryCategoryArgs, UpdateInventoryItemArgs, WristbandMaterialStockArgs,
};
use crate::services::{
    audit,
    stock::{self, WristbandMaterialDto},
};

pub(super) fn list_inventory_items(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListInventoryItemsArgs,
    clock: &dyn Clock,
) -> Result<Vec<ItemDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).list_items()?)
}

pub(super) fn list_inventory_categories(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListInventoryCategoriesArgs,
    clock: &dyn Clock,
) -> Result<Vec<CategoryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).list_categories()?)
}

pub(super) fn add_inventory_category(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: AddInventoryCategoryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).add_category(args.input)?)
}

pub(super) fn update_inventory_category(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: UpdateInventoryCategoryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    stock::update_category(
        tx,
        clock,
        &audit,
        &args.name,
        args.input,
        args.expected_version,
    )
}

pub(super) fn delete_inventory_categories(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeleteInventoryCategoriesArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).delete_categories(&args.names)?)
}

pub(super) fn add_inventory_item(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: AddInventoryItemArgs,
    clock: &dyn Clock,
) -> Result<ItemDto, CommandError> {
    let audit = audit(actor, clock)?;
    stock::add_item(tx, clock, &audit, args.input)
}

pub(super) fn update_inventory_item(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: UpdateInventoryItemArgs,
    clock: &dyn Clock,
) -> Result<ItemDto, CommandError> {
    let audit = audit(actor, clock)?;
    stock::update_item(tx, clock, &audit, &args.id, args.input)
}

pub(super) fn delete_inventory_items(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeleteInventoryItemsArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    stock::delete_items(tx, clock, &audit, &args.ids)
}

pub(super) fn record_inventory_stock_movement(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: RecordInventoryStockMovementArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    stock::record_movement(tx, clock, &audit, &args.id, args.input)
}

pub(super) fn list_inventory_stock_movements(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListInventoryStockMovementsArgs,
    clock: &dyn Clock,
) -> Result<Vec<StockMovementDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).list_stock_movements()?)
}

/// The code the Add dialog proposes (`ITM-0001`, …).
pub(super) fn next_inventory_item_code(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: NextInventoryItemCodeArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).next_item_code()?)
}

/// The sheets a wristband of `material` and `quantity` will use, and how
/// many are free; `None` when the material isn't stocked in sheets.
pub(super) fn wristband_material_stock(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: WristbandMaterialStockArgs,
    clock: &dyn Clock,
) -> Result<Option<WristbandMaterialDto>, CommandError> {
    let audit = audit(actor, clock)?;
    stock::wristband_material(
        tx,
        clock,
        &audit,
        args.wristband_id.as_deref(),
        &args.material,
        args.quantity,
    )
}

pub(super) fn list_inventory_opnames(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListInventoryOpnamesArgs,
    clock: &dyn Clock,
) -> Result<Vec<OpnameSummaryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).list_opnames()?)
}

pub(super) fn get_inventory_opname(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetInventoryOpnameArgs,
    clock: &dyn Clock,
) -> Result<OpnameDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).get_opname(&args.id)?)
}

/// A new draft, numbered in the local year (`utc_offset_minutes` east of UTC).
pub(super) fn create_inventory_opname(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreateInventoryOpnameArgs,
    clock: &dyn Clock,
) -> Result<OpnameDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).create_opname(&args.note, args.utc_offset_minutes)?)
}

pub(super) fn save_inventory_opname(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SaveInventoryOpnameArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).save_opname(&args.id, args.input)?)
}

pub(super) fn post_inventory_opname(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PostInventoryOpnameArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    stock::post_opname(tx, clock, &audit, &args.id)
}

pub(super) fn delete_inventory_opname(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeleteInventoryOpnameArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Inventory::new(tx, clock, &audit).delete_opname(&args.id)?)
}
