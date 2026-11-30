//! Tauri adapters for organizer pairing, the outbox, and the price editor.

use std::collections::HashSet;

use kemxtri_inventory::{Inventory, MATERIAL_CATEGORY};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_organizer::{Organizer, OrganizerError, OrganizerSettingsDto, OrganizerSettingsInput};
use kemxtri_organizer_core::price::{PriceError, PriceTable};
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, State};

use super::blocking;
use crate::{
    error::CommandError,
    state::AppState,
    workflows::organizer::{self, SyncReport},
};

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OrganizerPriceDraftDto {
    pub table: PriceTable,
    pub available_materials: Vec<String>,
    pub published_version: Option<u32>,
    pub waiting_to_send: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn organizer_settings(
    state: State<'_, AppState>,
) -> Result<OrganizerSettingsDto, CommandError> {
    let db = state.lock_db()?;
    Ok(Organizer::new(&db, &SystemClock).settings()?)
}

#[tauri::command]
#[specta::specta]
pub async fn save_organizer_settings(
    state: State<'_, AppState>,
    input: OrganizerSettingsInput,
) -> Result<OrganizerSettingsDto, CommandError> {
    let settings = {
        let db = state.lock_db()?;
        let organizer = Organizer::new(&db, &SystemClock);
        organizer.save_settings(&input)?;
        organizer.settings()?
    };
    state.organizer_sync.wake();
    Ok(settings)
}

#[tauri::command]
#[specta::specta]
pub async fn test_organizer_connection(
    app: AppHandle,
    input: OrganizerSettingsInput,
) -> Result<SyncReport, CommandError> {
    blocking(app, move |state| organizer::test_connection(state, &input)).await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_organizer_now(app: AppHandle) -> Result<SyncReport, CommandError> {
    let report = blocking(app.clone(), organizer::run_once).await?;
    let _ = app.emit(organizer::EVENT, &report);
    Ok(report)
}

#[tauri::command]
#[specta::specta]
pub async fn organizer_price_draft(
    state: State<'_, AppState>,
) -> Result<OrganizerPriceDraftDto, CommandError> {
    let db = state.lock_db()?;
    let names = material_names(&db)?;
    let organizer = Organizer::new(&db, &SystemClock);
    Ok(OrganizerPriceDraftDto {
        table: organizer.price_draft(&names)?,
        available_materials: names,
        published_version: organizer.published_version()?,
        waiting_to_send: organizer.has_pending_prices()?,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn save_organizer_price_draft(
    state: State<'_, AppState>,
    table: PriceTable,
) -> Result<(), CommandError> {
    save_table(&state, table, |_| Ok(()))
}

#[tauri::command]
#[specta::specta]
pub async fn publish_organizer_prices(
    state: State<'_, AppState>,
    table: PriceTable,
) -> Result<u32, CommandError> {
    let version = save_table(&state, table, |organizer| organizer.publish_prices())?;
    state.organizer_sync.wake();
    Ok(version)
}

fn save_table<T>(
    state: &AppState,
    table: PriceTable,
    finish: impl FnOnce(&Organizer<'_>) -> Result<T, OrganizerError>,
) -> Result<T, CommandError> {
    let db = state.lock_db()?;
    let names = material_names(&db)?;
    let organizer = Organizer::new(&db, &SystemClock);
    let current = organizer.price_draft(&names)?;
    // Preserve offered names removed or renamed in Inventory until the operator edits them.
    let allowed: HashSet<_> = names
        .iter()
        .chain(current.materials.iter().map(|m| &m.name))
        .map(|name| name.to_lowercase())
        .collect();
    for (index, material) in table.materials.iter().enumerate() {
        if !allowed.contains(&material.name.to_lowercase()) {
            return Err(
                OrganizerError::from(PriceError::UnknownMaterial { item: index as u32 }).into(),
            );
        }
    }
    organizer.save_price_draft(table)?;
    Ok(finish(&organizer)?)
}

fn material_names(db: &Connection) -> Result<Vec<String>, CommandError> {
    let inventory = Inventory::new(db, &SystemClock);
    let mut categories = HashSet::from([MATERIAL_CATEGORY.to_lowercase()]);
    for category in inventory.list_categories()? {
        if category
            .parent
            .as_deref()
            .is_some_and(|parent| parent.eq_ignore_ascii_case(MATERIAL_CATEGORY))
        {
            categories.insert(category.name.to_lowercase());
        }
    }
    Ok(inventory
        .list_items()?
        .into_iter()
        .filter(|item| categories.contains(&item.category.to_lowercase()))
        .map(|item| item.name)
        .collect())
}
