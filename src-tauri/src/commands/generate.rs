//! Generate: the print-ready PDF and the data file into a folder, with
//! progress and cancel; the sheet preview.

use kemxtri_export::ScopeDto;
use kemxtri_merge::ElementDto;
use tauri::State;
use tauri::ipc::Channel;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::canvas::RecordPreviewDto;
use crate::workflows::generate::{
    self, GeneratePlanDto, GenerateProgressDto, GenerateResultDto, SheetRangeDto,
};

/// What Generate would write for the wristband.
#[tauri::command]
#[specta::specta]
pub async fn generate_plan(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<GeneratePlanDto, CommandError> {
    generate::plan(&state, &wristband_id)
}

/// Writes the PDF and the data file into `folder`, reporting after each
/// sheet, then locks the wristband. A reprint (`sheets`, as printed) writes
/// the PDF only. Existing files are replaced only with `overwrite`.
#[tauri::command]
#[specta::specta]
pub async fn generate(
    state: State<'_, AppState>,
    wristband_id: String,
    folder: String,
    scope: ScopeDto,
    sheets: Option<SheetRangeDto>,
    overwrite: bool,
    on_progress: Channel<GenerateProgressDto>,
) -> Result<GenerateResultDto, CommandError> {
    generate::generate(
        &state,
        &wristband_id,
        &folder,
        scope,
        sheets,
        overwrite,
        on_progress,
    )
    .await
}

/// Stops the running generation after its current sheet.
#[tauri::command]
#[specta::specta]
pub async fn cancel_generate(state: State<'_, AppState>) -> Result<(), CommandError> {
    generate::cancel(&state);
    Ok(())
}

/// Sheet `sheet_no` rendered with the supplied canvas elements, `width_px` wide.
#[tauri::command]
#[specta::specta]
pub async fn sheet_preview(
    state: State<'_, AppState>,
    wristband_id: String,
    sheet_no: u32,
    width_px: u32,
    elements: Vec<ElementDto>,
) -> Result<RecordPreviewDto, CommandError> {
    generate::sheet_preview(&state, &wristband_id, sheet_no, width_px, elements).await
}
