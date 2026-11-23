//! Wristband preview: projects (settings) + artwork (PDF) + merge (panel
//! placement) + engine (PDF and raster).

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kemxtri_artwork::Artworks;
use kemxtri_engine::artwork::ArtworkPdf;
use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
use kemxtri_engine::wristband::{NumberPanel, QrPanel, WristbandScene, render_wristband_pdf};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_merge::{AddOns, SecurityCut, standard_placement};
use kemxtri_projects::{Projects, SecurityCutDto, WristbandDto};
use serde::Serialize;

use crate::error::CommandError;
use crate::state::AppState;

const MIN_WIDTH_PX: u32 = 400;
const MAX_WIDTH_PX: u32 = 4000;

/// A rendered preview. The PNG travels as base64 because
/// `tauri::ipc::Response` cannot appear in the typed bindings.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    pub png_base64: String,
    pub width_px: u32,
    pub height_px: u32,
}

/// Placeholder codes for the preview until the dataset module (M3) issues
/// real ones; M3 replaces these with record 1's codes. The prefix is the
/// category in capitals, letters and digits only, at most 4 characters, so
/// both texts always fit their panels.
pub fn sample_texts(category: &str) -> (String, String) {
    let mut prefix: String = category
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .take(4)
        .collect();
    if prefix.is_empty() {
        prefix = "WB".into();
    }
    (format!("{prefix}-1E7BD98D6C"), format!("{prefix}-000001"))
}

/// Renders the wristband with its current settings and artwork.
pub async fn wristband_preview(
    state: &AppState,
    wristband_id: &str,
    width_px: u32,
) -> Result<PreviewImage, CommandError> {
    let (wristband, artwork) = {
        let conn = state.lock_db()?;
        let wristband = Projects::new(&conn, &SystemClock).get_wristband(wristband_id)?;
        let artwork =
            Artworks::new(&conn, &SystemClock, &state.assets_dir).pdf_bytes(wristband_id)?;
        (wristband, artwork)
    };
    let width = width_px.clamp(MIN_WIDTH_PX, MAX_WIDTH_PX);
    tauri::async_runtime::spawn_blocking(move || render(&wristband, artwork, width))
        .await
        .map_err(|e| CommandError::Render {
            message: format!("Preview failed: {e}."),
        })?
}

fn render(
    wristband: &WristbandDto,
    artwork: Option<Vec<u8>>,
    width_px: u32,
) -> Result<PreviewImage, CommandError> {
    let artwork = artwork
        .map(|bytes| ArtworkPdf::from_bytes(Arc::new(bytes)))
        .transpose()?;
    let cut = match wristband.security_cut {
        SecurityCutDto::Left => SecurityCut::Left,
        SecurityCutDto::Right => SecurityCut::Right,
    };
    let placement = standard_placement(
        cut,
        AddOns {
            qr_code: wristband.qr_code,
            sequential_number: wristband.sequential_number,
        },
    );
    let (qr_text, number_text) = sample_texts(&wristband.category);
    let scene = WristbandScene {
        artwork: artwork.as_ref(),
        qr: placement.qr_panel_x_mm.map(|x_mm| QrPanel {
            x_mm,
            text: &qr_text,
        }),
        number: placement.number_panel_x_mm.map(|x_mm| NumberPanel {
            x_mm,
            text: &number_text,
        }),
    };
    let pdf = render_wristband_pdf(&scene, false)?;
    let png = HayroRasterizer.render_png(&pdf, 0, width_px)?;
    Ok(PreviewImage {
        png_base64: STANDARD.encode(&png.png),
        width_px: png.width_px,
        height_px: png.height_px,
    })
}
