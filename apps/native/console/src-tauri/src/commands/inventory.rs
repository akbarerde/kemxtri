//! The warehouse inventory. Every command is `async`, so it runs off the
//! main thread and never blocks the window.

use kemxtri_inventory::{
    CategoryDto, Inventory, InventoryError, ItemDto, ItemInput, OpnameDto, OpnameInput,
    OpnameSummaryDto, StockMovementDto, StockMovementInput,
};
use kemxtri_kernel::clock::SystemClock;
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::stock::{self, WristbandMaterialDto};

/// Runs `f` against the inventory facade over the locked database.
fn with_inventory<T>(
    state: &AppState,
    f: impl FnOnce(&Inventory) -> Result<T, InventoryError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let inventory = Inventory::new(&conn, &SystemClock);
    f(&inventory).map_err(CommandError::from)
}

/// Every item, by category then name.
#[tauri::command]
#[specta::specta]
pub async fn list_inventory_items(
    state: State<'_, AppState>,
) -> Result<Vec<ItemDto>, CommandError> {
    with_inventory(&state, |i| i.list_items())
}

#[tauri::command]
#[specta::specta]
pub async fn list_inventory_categories(
    state: State<'_, AppState>,
) -> Result<Vec<CategoryDto>, CommandError> {
    with_inventory(&state, |i| i.list_categories())
}

#[tauri::command]
#[specta::specta]
pub async fn add_inventory_category(
    state: State<'_, AppState>,
    input: CategoryDto,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.add_category(input))
}

#[tauri::command]
#[specta::specta]
pub async fn update_inventory_category(
    state: State<'_, AppState>,
    name: String,
    input: CategoryDto,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.update_category(&name, input))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_inventory_categories(
    state: State<'_, AppState>,
    names: Vec<String>,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.delete_categories(&names))
}

#[tauri::command]
#[specta::specta]
pub async fn add_inventory_item(
    state: State<'_, AppState>,
    input: ItemInput,
) -> Result<ItemDto, CommandError> {
    with_inventory(&state, |i| i.add_item(input))
}

#[tauri::command]
#[specta::specta]
pub async fn update_inventory_item(
    state: State<'_, AppState>,
    id: String,
    input: ItemInput,
) -> Result<ItemDto, CommandError> {
    with_inventory(&state, |i| i.update_item(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_inventory_items(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.delete_items(&ids))
}

#[tauri::command]
#[specta::specta]
pub async fn record_inventory_stock_movement(
    state: State<'_, AppState>,
    id: String,
    input: StockMovementInput,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.record_stock_movement(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn list_inventory_stock_movements(
    state: State<'_, AppState>,
) -> Result<Vec<StockMovementDto>, CommandError> {
    with_inventory(&state, |i| i.list_stock_movements())
}

/// The code the Add dialog proposes (`ITM-0001`, …).
#[tauri::command]
#[specta::specta]
pub async fn next_inventory_item_code(state: State<'_, AppState>) -> Result<String, CommandError> {
    with_inventory(&state, |i| i.next_item_code())
}

/// The sheets a wristband of `material` and `quantity` will use, and how
/// many are free; `None` when the material isn't stocked in sheets.
#[tauri::command]
#[specta::specta]
pub async fn wristband_material_stock(
    state: State<'_, AppState>,
    wristband_id: Option<String>,
    material: String,
    quantity: u32,
) -> Result<Option<WristbandMaterialDto>, CommandError> {
    stock::wristband_material(&state, wristband_id.as_deref(), &material, quantity)
}

#[tauri::command]
#[specta::specta]
pub async fn list_inventory_opnames(
    state: State<'_, AppState>,
) -> Result<Vec<OpnameSummaryDto>, CommandError> {
    with_inventory(&state, |i| i.list_opnames())
}

#[tauri::command]
#[specta::specta]
pub async fn get_inventory_opname(
    state: State<'_, AppState>,
    id: String,
) -> Result<OpnameDto, CommandError> {
    with_inventory(&state, |i| i.get_opname(&id))
}

/// A new draft, numbered in the local year (`utc_offset_minutes` east of UTC).
#[tauri::command]
#[specta::specta]
pub async fn create_inventory_opname(
    state: State<'_, AppState>,
    note: String,
    utc_offset_minutes: i32,
) -> Result<OpnameDto, CommandError> {
    with_inventory(&state, |i| i.create_opname(&note, utc_offset_minutes))
}

#[tauri::command]
#[specta::specta]
pub async fn save_inventory_opname(
    state: State<'_, AppState>,
    id: String,
    input: OpnameInput,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.save_opname(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn post_inventory_opname(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.post_opname(&id))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_inventory_opname(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), CommandError> {
    with_inventory(&state, |i| i.delete_opname(&id))
}
