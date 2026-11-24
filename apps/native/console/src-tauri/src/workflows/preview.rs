//! Wristband preview: projects (settings) + artwork (PDF) + engine (PDF
//! and raster). Fields placed on the canvas join it in R3.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use kemxtri_artwork::{ArtworkFitDto, ArtworkKindDto, Artworks};
use kemxtri_engine::artwork::{Artwork, ArtworkFit, PlacedArtwork};
use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::Projects;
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

/// Renders the wristband with its current settings and artwork.
pub async fn wristband_preview(
    state: &AppState,
    wristband_id: &str,
    width_px: u32,
) -> Result<PreviewImage, CommandError> {
    let artwork = {
        let conn = state.lock_db()?;
        Projects::new(&conn, &SystemClock).get_wristband(wristband_id)?;
        Artworks::new(&conn, &SystemClock, &state.assets_dir).bytes(wristband_id)?
    };
    let width = width_px.clamp(MIN_WIDTH_PX, MAX_WIDTH_PX);
    tauri::async_runtime::spawn_blocking(move || render(artwork, width))
        .await
        .map_err(|e| CommandError::Render {
            message: format!("Preview failed: {e}."),
        })?
}

fn render(
    artwork: Option<(ArtworkKindDto, ArtworkFitDto, Vec<u8>)>,
    width_px: u32,
) -> Result<PreviewImage, CommandError> {
    let artwork = artwork
        .map(|(_, fit, bytes)| Artwork::from_bytes(Arc::new(bytes)).map(|a| (a, fit)))
        .transpose()?;
    let scene = WristbandScene {
        artwork: artwork.as_ref().map(|(artwork, fit)| PlacedArtwork {
            artwork,
            fit: match fit {
                ArtworkFitDto::Exact => ArtworkFit::Exact,
                ArtworkFitDto::Fill => ArtworkFit::Fill,
                ArtworkFitDto::Fit => ArtworkFit::Fit,
            },
        }),
        qr: None,
        number: None,
    };
    let pdf = render_wristband_pdf(&scene, false)?;
    let png = HayroRasterizer.render_png(&pdf, 0, width_px)?;
    Ok(PreviewImage {
        png_base64: STANDARD.encode(&png.png),
        width_px: png.width_px,
        height_px: png.height_px,
    })
}
