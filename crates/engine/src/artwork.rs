//! An artwork PDF ready to be embedded.

use std::sync::Arc;

use hayro_syntax::Pdf;

use crate::error::EngineError;
use crate::inspect::{load, trim_box};

/// Page 1 of an artwork PDF, plus where its trim box sits inside the crop
/// box (which is what an embedded page's XObject shows).
pub struct ArtworkPdf {
    pub(crate) pdf: Pdf,
    /// Trim box origin minus crop box origin, in points.
    pub(crate) trim_offset_pt: (f64, f64),
}

impl ArtworkPdf {
    /// Parses `bytes`. Size and rotation rules are the caller's to enforce.
    pub fn from_bytes(bytes: Arc<Vec<u8>>) -> Result<ArtworkPdf, EngineError> {
        let pdf = load(bytes)?;
        let trim_offset_pt = {
            let pages = pdf.pages();
            let page = pages.first().ok_or(EngineError::NoPages)?;
            let crop = page.intersected_crop_box();
            let trim = trim_box(page);
            (trim.x0 - crop.x0, trim.y0 - crop.y0)
        };
        Ok(ArtworkPdf {
            pdf,
            trim_offset_pt,
        })
    }
}
