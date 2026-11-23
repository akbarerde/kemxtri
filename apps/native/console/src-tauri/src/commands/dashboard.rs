//! The dashboard overview.

use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::dashboard::{self, DashboardOverview};

#[tauri::command]
#[specta::specta]
pub async fn dashboard_overview(
    state: State<'_, AppState>,
) -> Result<DashboardOverview, CommandError> {
    dashboard::overview(&state)
}
