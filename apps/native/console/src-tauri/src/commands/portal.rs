//! Tauri adapters for portal pairing, the outbox, and the price editor.

use std::collections::HashSet;

use kemxtri_inventory::{Inventory, MATERIAL_CATEGORY};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_portal::{Portal, PortalError, PortalSettingsDto, PortalSettingsInput};
use kemxtri_portal_core::price::{PriceError, PriceTable};
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Emitter, State};

use super::blocking;
use crate::{
    error::CommandError,
    state::AppState,
    workflows::portal::{self, SyncReport},
};

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PortalPriceDraftDto {
    pub table: PriceTable,
    pub available_materials: Vec<String>,
    pub published_version: Option<u32>,
    pub waiting_to_send: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn portal_settings(
    state: State<'_, AppState>,
) -> Result<PortalSettingsDto, CommandError> {
    let db = state.lock_db()?;
    Ok(Portal::new(&db, &SystemClock).settings()?)
}

#[tauri::command]
#[specta::specta]
pub async fn save_portal_settings(
    state: State<'_, AppState>,
    input: PortalSettingsInput,
) -> Result<PortalSettingsDto, CommandError> {
    let settings = {
        let db = state.lock_db()?;
        let portal = Portal::new(&db, &SystemClock);
        portal.save_settings(&input)?;
        portal.settings()?
    };
    state.portal_sync.wake();
    Ok(settings)
}

#[tauri::command]
#[specta::specta]
pub async fn test_portal_connection(
    app: AppHandle,
    input: PortalSettingsInput,
) -> Result<SyncReport, CommandError> {
    blocking(app, move |state| portal::test_connection(state, &input)).await
}

#[tauri::command]
#[specta::specta]
pub async fn sync_portal_now(app: AppHandle) -> Result<SyncReport, CommandError> {
    let report = blocking(app.clone(), portal::run_once).await?;
    let _ = app.emit(portal::EVENT, &report);
    Ok(report)
}

#[tauri::command]
#[specta::specta]
pub async fn portal_price_draft(
    state: State<'_, AppState>,
) -> Result<PortalPriceDraftDto, CommandError> {
    let db = state.lock_db()?;
    let names = material_names(&db)?;
    let portal = Portal::new(&db, &SystemClock);
    Ok(PortalPriceDraftDto {
        table: portal.price_draft(&names)?,
        available_materials: names,
        published_version: portal.published_version()?,
        waiting_to_send: portal.has_pending_prices()?,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn save_portal_price_draft(
    state: State<'_, AppState>,
    table: PriceTable,
) -> Result<(), CommandError> {
    save_table(&state, table, |_| Ok(()))
}

#[tauri::command]
#[specta::specta]
pub async fn publish_portal_prices(
    state: State<'_, AppState>,
    table: PriceTable,
) -> Result<u32, CommandError> {
    let version = save_table(&state, table, |portal| portal.publish_prices())?;
    state.portal_sync.wake();
    Ok(version)
}

fn save_table<T>(
    state: &AppState,
    table: PriceTable,
    finish: impl FnOnce(&Portal<'_>) -> Result<T, PortalError>,
) -> Result<T, CommandError> {
    let db = state.lock_db()?;
    let names = material_names(&db)?;
    let portal = Portal::new(&db, &SystemClock);
    let current = portal.price_draft(&names)?;
    // Preserve offered names removed or renamed in Inventory until the operator edits them.
    let allowed: HashSet<_> = names
        .iter()
        .chain(current.materials.iter().map(|m| &m.name))
        .map(|name| name.to_lowercase())
        .collect();
    for (index, material) in table.materials.iter().enumerate() {
        if !allowed.contains(&material.name.to_lowercase()) {
            return Err(
                PortalError::from(PriceError::UnknownMaterial { item: index as u32 }).into(),
            );
        }
    }
    portal.save_price_draft(table)?;
    Ok(finish(&portal)?)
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
