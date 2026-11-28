//! The warehouse inventory. Every command is `async`, so it runs off the
//! main thread and never blocks the window.

use kemxtri_inventory::{
    CategoryDto, Inventory, InventoryError, ItemDto, ItemInput, StockMovementDto,
    StockMovementInput,
};
use kemxtri_kernel::clock::SystemClock;
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;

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
