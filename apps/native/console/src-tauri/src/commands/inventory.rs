//! The warehouse inventory. Every command is `async`, so it runs off the
//! main thread and never blocks the window.

use kemxtri_inventory::{Inventory, InventoryError, ItemDto, ItemInput};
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
