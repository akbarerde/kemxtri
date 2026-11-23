//! [`PdfInspector`] backed by the print engine.

use kemxtri_engine::EngineError;
use kemxtri_engine::inspect::inspect_pdf;

use crate::application::ports::{InspectFailure, PdfInspector};
use crate::domain::ArtworkFacts;

pub(crate) struct EngineInspector;

impl PdfInspector for EngineInspector {
    fn inspect(&self, bytes: &[u8]) -> Result<ArtworkFacts, InspectFailure> {
        match inspect_pdf(bytes) {
            Ok(facts) => Ok(ArtworkFacts {
                page_count: facts.page_count,
                rotation_deg: facts.rotation_deg,
                trim_width_mm: facts.trim_width_mm,
                trim_height_mm: facts.trim_height_mm,
            }),
            Err(EngineError::EncryptedPdf) => Err(InspectFailure::Encrypted),
            Err(_) => Err(InspectFailure::Unreadable),
        }
    }
}
