//! The canvas: a wristband's layout of text and QR elements, the standard
//! presets, element outlines for the editor, a row's preview and the
//! preflight over every row.

use kemxtri_merge::{ElementDto, FontDto, LayoutDto};
use tauri::State;

use crate::error::CommandError;
use crate::state::AppState;
use crate::workflows::canvas::{
    self, ElementShapeDto, PreflightIssueDto, PresetDto, RecordPreviewDto, TextMetricsDto,
};

#[tauri::command]
#[specta::specta]
pub async fn get_layout(
    state: State<'_, AppState>,
    wristband_id: String,
) -> Result<LayoutDto, CommandError> {
    canvas::layout(&state, &wristband_id)
}

/// Saves the layout; refused while the wristband is locked.
#[tauri::command]
#[specta::specta]
pub async fn save_layout(
    state: State<'_, AppState>,
    wristband_id: String,
    elements: Vec<ElementDto>,
) -> Result<LayoutDto, CommandError> {
    canvas::save(&state, &wristband_id, elements)
}

/// The elements of a standard preset for the wristband's security cut.
#[tauri::command]
#[specta::specta]
pub async fn layout_presets(
    state: State<'_, AppState>,
    wristband_id: String,
    preset: PresetDto,
    column: String,
    with_qr: bool,
) -> Result<Vec<ElementDto>, CommandError> {
    canvas::presets(&state, &wristband_id, preset, &column, with_qr)
}

/// Each element's outline (SVG path data in element-local mm) for its
/// value, with what is wrong with it, if anything.
#[tauri::command]
#[specta::specta]
pub async fn element_shapes(
    elements: Vec<ElementDto>,
    values: Vec<String>,
) -> Result<Vec<ElementShapeDto>, CommandError> {
    Ok(canvas::shapes(&elements, &values))
}

/// Row `row_no` (from 1) rendered with the supplied canvas elements,
/// `width_px` wide (clamped to 400–4000).
#[tauri::command]
#[specta::specta]
pub async fn record_preview(
    state: State<'_, AppState>,
    wristband_id: String,
    row_no: u32,
    width_px: u32,
    elements: Vec<ElementDto>,
) -> Result<RecordPreviewDto, CommandError> {
    canvas::record_preview(&state, &wristband_id, row_no, width_px, elements).await
}

/// The widest value of `column` in `font` and the cap height, at 1 pt, so
/// a text box can fit its text; `None` when there is nothing to measure.
#[tauri::command]
#[specta::specta]
pub async fn text_metrics(
    state: State<'_, AppState>,
    wristband_id: String,
    column: String,
    font: FontDto,
) -> Result<Option<TextMetricsDto>, CommandError> {
    canvas::text_metrics(&state, &wristband_id, &column, font).await
}

/// Problems the supplied canvas elements have with the data, over every row.
#[tauri::command]
#[specta::specta]
pub async fn check_layout(
    state: State<'_, AppState>,
    wristband_id: String,
    elements: Vec<ElementDto>,
) -> Result<Vec<PreflightIssueDto>, CommandError> {
    canvas::check(&state, &wristband_id, elements).await
}
