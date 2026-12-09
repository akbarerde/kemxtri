//! The rendered preview of one wristband.

use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::preview::{self, PreviewImage};

/// A PNG of the wristband as it will print, `width_px` wide (clamped to
/// 400–4000).
#[tauri::command]
#[specta::specta]
pub async fn wristband_preview(
    state: State<'_, AppState>,
    wristband_id: String,
    width_px: u32,
) -> Result<PreviewImage, CommandError> {
    preview::wristband_preview(&state, &wristband_id, width_px).await
}
