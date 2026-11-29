//! Customer and supplier commands.

use kemxtri_kernel::clock::SystemClock;
use kemxtri_partners::{PartnerDto, PartnerInput, PartnerKind, Partners, PartnersError};
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::finance::guard_supplier_delete;

fn with_partners<T>(
    state: &AppState,
    f: impl FnOnce(&Partners) -> Result<T, PartnersError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let partners = Partners::new(&conn, &SystemClock);
    f(&partners).map_err(CommandError::from)
}

#[tauri::command]
#[specta::specta]
pub async fn list_partners(
    state: State<'_, AppState>,
    kind: PartnerKind,
) -> Result<Vec<PartnerDto>, CommandError> {
    with_partners(&state, |partners| partners.list(kind))
}

#[tauri::command]
#[specta::specta]
pub async fn next_partner_code(
    state: State<'_, AppState>,
    kind: PartnerKind,
) -> Result<String, CommandError> {
    with_partners(&state, |partners| partners.next_code(kind))
}

#[tauri::command]
#[specta::specta]
pub async fn add_partner(
    state: State<'_, AppState>,
    kind: PartnerKind,
    input: PartnerInput,
) -> Result<PartnerDto, CommandError> {
    with_partners(&state, |partners| partners.add(kind, input))
}

#[tauri::command]
#[specta::specta]
pub async fn update_partner(
    state: State<'_, AppState>,
    id: String,
    input: PartnerInput,
) -> Result<PartnerDto, CommandError> {
    with_partners(&state, |partners| partners.update(&id, input))
}

#[tauri::command]
#[specta::specta]
pub async fn set_partner_active(
    state: State<'_, AppState>,
    id: String,
    active: bool,
) -> Result<PartnerDto, CommandError> {
    with_partners(&state, |partners| partners.set_active(&id, active))
}

#[tauri::command]
#[specta::specta]
pub async fn delete_partners(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    guard_supplier_delete(&tx, &ids)?;
    Partners::new(&tx, &SystemClock).delete(&ids)?;
    tx.commit()?;
    Ok(())
}
