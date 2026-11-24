//! The dashboard overview.

use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::dashboard::{self, DashboardOverview};

#[tauri::command]
#[specta::specta]
pub async fn dashboard_overview(
    state: State<'_, AppState>,
    utc_offset_minutes: i32,
) -> Result<DashboardOverview, CommandError> {
    dashboard::overview(&state, utc_offset_minutes)
}
