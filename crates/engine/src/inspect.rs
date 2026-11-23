//! Facts about a PDF that callers validate against their own rules.

use std::sync::Arc;

use hayro_syntax::object::Rect;
use hayro_syntax::object::dict::keys::TRIM_BOX;
use hayro_syntax::page::{Page, Rotation};
use hayro_syntax::{LoadPdfError, Pdf};

use crate::error::EngineError;

const MM_PER_PT: f64 = 25.4 / 72.0;

/// What a PDF's first page looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PdfFacts {
    pub page_count: usize,
    /// `/Rotate` of page 1, normalized to 0, 90, 180 or 270.
    pub rotation_deg: u16,
    /// Trim box of page 1 (see [`trim_box`]); 0 × 0 when there are no pages.
    pub trim_width_mm: f64,
    pub trim_height_mm: f64,
}

/// Reads the page count, rotation and trim size of `bytes`.
pub fn inspect_pdf(bytes: &[u8]) -> Result<PdfFacts, EngineError> {
    let pdf = load(Arc::new(bytes.to_vec()))?;
    let pages = pdf.pages();
    let Some(first) = pages.first() else {
        return Ok(PdfFacts {
            page_count: 0,
            rotation_deg: 0,
            trim_width_mm: 0.0,
            trim_height_mm: 0.0,
        });
    };
    let trim = trim_box(first);
    Ok(PdfFacts {
        page_count: pages.len(),
        rotation_deg: match first.rotation() {
            Rotation::None => 0,
            Rotation::Horizontal => 90,
            Rotation::Flipped => 180,
            Rotation::FlippedHorizontal => 270,
        },
        trim_width_mm: trim.width() * MM_PER_PT,
        trim_height_mm: trim.height() * MM_PER_PT,
    })
}

/// Parses a PDF, mapping load failures to engine errors.
pub(crate) fn load(bytes: Arc<Vec<u8>>) -> Result<Pdf, EngineError> {
    Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => EngineError::EncryptedPdf,
        LoadPdfError::Invalid => EngineError::UnreadablePdf,
    })
}

/// The page's `/TrimBox` intersected with its MediaBox, or the CropBox
/// intersected with the MediaBox when there is no TrimBox. In points.
pub(crate) fn trim_box(page: &Page<'_>) -> Rect {
    match page.raw().get::<Rect>(TRIM_BOX) {
        Some(trim) => normalized(trim).intersect(page.media_box()),
        None => page.intersected_crop_box(),
    }
}

fn normalized(r: Rect) -> Rect {
    Rect::new(
        r.x0.min(r.x1),
        r.y0.min(r.y1),
        r.x0.max(r.x1),
        r.y0.max(r.y1),
    )
}
