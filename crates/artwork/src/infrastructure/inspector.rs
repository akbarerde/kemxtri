//! [`ArtworkInspector`] over the print engine.

use kemxtri_engine::EngineError;
use kemxtri_engine::artwork::{ImageKind, inspect_image};
use kemxtri_engine::inspect::inspect_pdf;

use crate::application::ports::{ArtworkInspector, InspectFailure};
use crate::domain::{ArtworkFacts, ArtworkKind};

pub(crate) struct EngineInspector;

impl ArtworkInspector for EngineInspector {
    fn inspect(&self, bytes: &[u8]) -> Result<ArtworkFacts, InspectFailure> {
        if bytes.starts_with(b"%PDF") {
            return match inspect_pdf(bytes) {
                Ok(facts) => Ok(ArtworkFacts::Pdf {
                    page_count: facts.page_count,
                    rotation_deg: facts.rotation_deg,
                    trim_width_mm: facts.trim_width_mm,
                    trim_height_mm: facts.trim_height_mm,
                }),
                Err(EngineError::EncryptedPdf) => Err(InspectFailure::Encrypted),
                Err(_) => Err(InspectFailure::UnreadablePdf),
            };
        }
        match inspect_image(bytes) {
            Ok(facts) => Ok(ArtworkFacts::Image {
                kind: match facts.kind {
                    ImageKind::Png => ArtworkKind::Png,
                    ImageKind::Jpeg => ArtworkKind::Jpeg,
                },
                width_px: facts.width_px,
                height_px: facts.height_px,
            }),
            Err(EngineError::UnsupportedArtwork) => Err(InspectFailure::Unsupported),
            Err(EngineError::ImageTooLarge) => Err(InspectFailure::ImageTooLarge),
            Err(EngineError::RotatedImage) => Err(InspectFailure::RotatedImage),
            Err(_) => Err(InspectFailure::UnreadableImage),
        }
    }
}
