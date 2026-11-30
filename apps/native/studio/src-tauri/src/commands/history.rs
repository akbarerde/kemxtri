//! Export History and the Code Registry.

use kemxtri_dataset::CodeTotalsDto;
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::history::{self, CodeSearchDto, HistoryRunDto};

/// Every Generate run, newest first, with project and wristband names.
#[tauri::command]
#[specta::specta]
pub async fn export_history(
    state: State<'_, AppState>,
) -> Result<Vec<HistoryRunDto>, CommandError> {
    history::export_history(&state)
}

/// Issued codes containing `query` (any case), an exact match first.
#[tauri::command]
#[specta::specta]
pub async fn search_codes(
    state: State<'_, AppState>,
    query: String,
) -> Result<CodeSearchDto, CommandError> {
    history::search_codes(&state, &query)
}

/// How many UIDs are active and retired.
#[tauri::command]
#[specta::specta]
pub async fn code_totals(state: State<'_, AppState>) -> Result<CodeTotalsDto, CommandError> {
    history::code_totals(&state)
}
