//! Shared Organizer proof and Studio sample PDF for an order-item design revision.

mod approval;

pub use approval::{
    Access, Action, Decision, DesignProof, ItemScope, ProofArtifacts, ProofBinding,
};
pub use kemxtri_artwork::ArtworkFitDto as Fit;

use std::sync::{Arc, OnceLock};

use kemxtri_artwork::Artworks;
use kemxtri_engine::artwork::{Artwork, ArtworkFit, PlacedArtwork};
use kemxtri_engine::assets::JAPAN_COLOR_2001_COATED;
use kemxtri_engine::element::{Element, ElementContent, PanelRect, TextAlign, TextFit};
use kemxtri_engine::layout::{WRISTBAND_HEIGHT, WRISTBAND_WIDTH};
use kemxtri_engine::qr::QrSymbol;
use kemxtri_engine::raster::{HayroRasterizer, Rasterizer};
use kemxtri_engine::text::{Font, FontFace};
use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
use moxcms::{ColorProfile, Layout, RenderingIntent, TransformF32Executor, TransformOptions};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub type Sha256Digest = [u8; 32];
const VERSION: u8 = 1;
const PROOF_WIDTH_PX: u32 = 1200;
const QUIET_ZONE_MODULES: f64 = 4.0;
const QR_PANEL_CMYK: [f32; 4] = [0.0; 4];
const FONT: FontFace = FontFace::GeistMonoBold;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRevision {
    pub template_id: String,
    pub revision_id: String,
    pub width_mm: f64,
    pub height_mm: f64,
    pub bleed_mm: f64,
    pub safe_area: RectMm,
    pub number_zone: RectMm,
    pub qr_zone: RectMm,
    pub allowed_features: Vec<Features>,
    pub min_font_pt: f64,
    pub min_qr_module_mm: f64,
    pub min_qr_contrast: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Features {
    pub number: bool,
    pub qr: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RectMm {
    pub x_mm: f64,
    pub y_mm: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

impl RectMm {
    fn contains(self, other: Self) -> bool {
        other.width_mm > 0.0
            && other.height_mm > 0.0
            && other.x_mm >= self.x_mm
            && other.y_mm >= self.y_mm
            && other.x_mm + other.width_mm <= self.x_mm + self.width_mm
            && other.y_mm + other.height_mm <= self.y_mm + self.height_mm
    }

    fn overlaps(self, other: Self) -> bool {
        self.x_mm < other.x_mm + other.width_mm
            && other.x_mm < self.x_mm + self.width_mm
            && self.y_mm < other.y_mm + other.height_mm
            && other.y_mm < self.y_mm + self.height_mm
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignRevision {
    pub version: u8,
    pub scope: ItemScope,
    pub revision_id: String,
    pub template_revision_id: String,
    pub quantity: u32,
    pub artwork: Option<ArtworkRef>,
    pub number: Option<NumberLayer>,
    pub qr: Option<QrLayer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtworkRef {
    pub asset_id: String,
    pub sha256: Sha256Digest,
    pub fit: Fit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumberLayer {
    pub prefix: String,
    pub start_from: u32,
    pub digits: u8,
    pub rect: RectMm,
    pub size_pt: f64,
    pub rgb: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QrLayer {
    pub prefix: String,
    pub uid_digits: u8,
    pub x_mm: f64,
    pub y_mm: f64,
    /// QR ink size. The renderer adds four white modules on each side.
    pub size_mm: f64,
    pub rgb: [u8; 3],
}

#[derive(Debug, thiserror::Error)]
pub enum DesignError {
    #[error("design access denied")]
    Forbidden,
    #[error("unsupported or mismatched design or template revision")]
    Revision,
    #[error("invalid print template")]
    Template,
    #[error("the template does not offer this feature combination")]
    Features,
    #[error("prefix must be up to four ASCII alphanumeric characters")]
    Prefix,
    #[error("quantity, digits or start value exceeds the design's numbering capacity")]
    Capacity,
    #[error("printed number exceeds its print zone or font bounds")]
    NumberZone,
    #[error("QR module size, contrast or quiet zone fails preflight")]
    QrZone,
    #[error("could not measure QR contrast with the print color profile")]
    PrintColorProfile,
    #[error("artwork does not match the reference or the allowed file constraints")]
    Artwork,
    #[error("the current proof requires an approval for this item")]
    ApprovalRequired,
    #[error("the current proof requires Studio technical review")]
    ReviewRequired,
    #[error(transparent)]
    Render(#[from] kemxtri_engine::EngineError),
    #[error(transparent)]
    Serialize(#[from] serde_json::Error),
}

impl DesignRevision {
    /// Generates the fixed-size proof seen by Organizer and a sample PDF for
    /// Studio. Resolve the template and private asset from this revision first.
    /// The QR uses a sample payload and does not allocate any UID.
    pub fn render_proof(
        &self,
        access: &Access,
        template: &TemplateRevision,
        artwork_bytes: Option<Vec<u8>>,
    ) -> Result<DesignProof, DesignError> {
        access.require_scope(&self.scope)?;
        let mut design = self.clone();
        if let Some(number) = &mut design.number {
            normalize_prefix(&mut number.prefix)?;
        }
        if let Some(qr) = &mut design.qr {
            normalize_prefix(&mut qr.prefix)?;
        }
        design.validate_template(template)?;
        let number_value = design.number.as_ref().map(|number| {
            format!(
                "{}{:0width$}",
                number.prefix,
                number.start_from,
                width = usize::from(number.digits)
            )
        });
        let qr_value = design
            .qr
            .as_ref()
            .map(|qr| format!("{}{}", qr.prefix, "0".repeat(usize::from(qr.uid_digits))));
        let number = design
            .number
            .as_ref()
            .zip(number_value.as_deref())
            .map(|(layer, value)| layer.element(value, template, design.quantity))
            .transpose()?;
        let qr = design
            .qr
            .as_ref()
            .zip(qr_value.as_deref())
            .map(|(layer, value)| layer.element(value, template, design.quantity))
            .transpose()?;
        if let (Some(number), Some((_, qr_panel))) = (&design.number, &qr)
            && number.rect.overlaps(*qr_panel)
        {
            return Err(DesignError::QrZone);
        }

        let artwork = load_artwork(design.artwork.as_mut(), artwork_bytes)?;
        let elements: Vec<_> = number
            .into_iter()
            .chain(qr.map(|(element, _)| element))
            .collect();
        let scene = WristbandScene {
            artwork: artwork
                .as_ref()
                .map(|(artwork, fit)| PlacedArtwork { artwork, fit: *fit }),
            elements: &elements,
        };
        let pdf = render_wristband_pdf(&scene, false)?;
        let png = HayroRasterizer.render_png(&pdf, 0, PROOF_WIDTH_PX)?.png;
        let design_json = serde_json::to_vec(&design)?;
        let template_json = serde_json::to_vec(template)?;
        let binding = ProofBinding {
            scope: design.scope.clone(),
            design_revision_id: design.revision_id.clone(),
            template_revision_id: design.template_revision_id.clone(),
            design_sha256: digest(&design_json),
            template_sha256: digest(&template_json),
            asset_sha256: design.artwork.map(|asset| asset.sha256),
            preview_sha256: digest(&png),
            pdf_sha256: digest(&pdf),
        };
        Ok(DesignProof::new(
            binding,
            png,
            pdf,
            design_json,
            template_json,
        ))
    }

    fn validate_template(&self, template: &TemplateRevision) -> Result<(), DesignError> {
        if self.version != VERSION
            || self.revision_id.is_empty()
            || template.template_id.is_empty()
            || self.template_revision_id.is_empty()
            || self.template_revision_id != template.revision_id
        {
            return Err(DesignError::Revision);
        }
        if self.quantity == 0 {
            return Err(DesignError::Capacity);
        }
        // The legacy renderer clips touching slots to 225 × 20 mm.
        if template.width_mm != WRISTBAND_WIDTH
            || template.height_mm != WRISTBAND_HEIGHT
            || template.bleed_mm != 0.0
        {
            return Err(DesignError::Template);
        }
        let trim = RectMm {
            x_mm: 0.0,
            y_mm: 0.0,
            width_mm: template.width_mm,
            height_mm: template.height_mm,
        };
        if !trim.contains(template.safe_area)
            || !template.safe_area.contains(template.number_zone)
            || !template.safe_area.contains(template.qr_zone)
            || !positive(template.min_font_pt)
            || !positive(template.min_qr_module_mm)
            || !(template.min_qr_contrast > 1.0 && template.min_qr_contrast <= 21.0)
        {
            return Err(DesignError::Template);
        }
        let features = Features {
            number: self.number.is_some(),
            qr: self.qr.is_some(),
        };
        if !template.allowed_features.contains(&features) {
            return Err(DesignError::Features);
        }
        Ok(())
    }
}

impl NumberLayer {
    fn element<'a>(
        &self,
        value: &'a str,
        template: &TemplateRevision,
        quantity: u32,
    ) -> Result<Element<'a>, DesignError> {
        if !(1..=6).contains(&self.digits)
            || u64::from(self.start_from) + u64::from(quantity) > 10_u64.pow(self.digits.into())
        {
            return Err(DesignError::Capacity);
        }
        if !positive(self.size_pt)
            || self.size_pt < template.min_font_pt
            || !template.number_zone.contains(self.rect)
        {
            return Err(DesignError::NumberZone);
        }
        self.check_range_ink(value, self.start_from + quantity - 1)?;
        let content = ElementContent::Text {
            value,
            font: FONT,
            size_pt: self.size_pt,
            align: TextAlign::Center,
            fit: TextFit::Advance,
        };
        Ok(element(self.rect, content, cmyk(self.rgb), None))
    }

    fn check_range_ink(&self, value: &str, end: u32) -> Result<(), DesignError> {
        let font = Font::get(FONT);
        let baseline = (self.rect.height_mm + font.cap_height_mm(self.size_pt)) / 2.0;
        let mut sample = value.to_owned();
        // In the bundled monospace face, changing a digit preserves every glyph's
        // origin. Each position needs at most ten checks regardless of quantity.
        for place in 0..u32::from(self.digits) {
            let divisor = 10_u32.pow(place);
            let first = self.start_from / divisor;
            let last = (end / divisor).min(first + 9);
            let index = sample.len() - 1 - place as usize;
            for quotient in first..=last {
                let digit = (quotient % 10) as usize;
                sample.replace_range(index..index + 1, &"0123456789"[digit..digit + 1]);
                let (advance, bounds) = font.text_metrics_mm(&sample, self.size_pt)?;
                let [left, bottom, right, top] = bounds.ok_or(DesignError::NumberZone)?;
                let x = (self.rect.width_mm - advance) / 2.0;
                if x + left < 0.0
                    || x + right > self.rect.width_mm
                    || baseline - top < 0.0
                    || baseline - bottom > self.rect.height_mm
                {
                    return Err(DesignError::NumberZone);
                }
            }
            sample.replace_range(index..index + 1, &value[index..index + 1]);
        }
        Ok(())
    }
}

impl QrLayer {
    fn element<'a>(
        &self,
        value: &'a str,
        template: &TemplateRevision,
        quantity: u32,
    ) -> Result<(Element<'a>, RectMm), DesignError> {
        if !(1..=10).contains(&self.uid_digits)
            || u64::from(quantity) > 10_u64.pow(self.uid_digits.into())
        {
            return Err(DesignError::Capacity);
        }
        let module_mm = self.size_mm / QrSymbol::modules_for(value)? as f64;
        let quiet_mm = QUIET_ZONE_MODULES * module_mm;
        let panel_size_mm = self.size_mm + 2.0 * quiet_mm;
        let panel = RectMm {
            x_mm: self.x_mm - quiet_mm,
            y_mm: self.y_mm - quiet_mm,
            width_mm: panel_size_mm,
            height_mm: panel_size_mm,
        };
        let ink = cmyk(self.rgb);
        if module_mm < template.min_qr_module_mm
            || !template.qr_zone.contains(panel)
            || print_contrast(ink)? < template.min_qr_contrast
        {
            return Err(DesignError::QrZone);
        }
        let rect = RectMm {
            x_mm: self.x_mm,
            y_mm: self.y_mm,
            width_mm: self.size_mm,
            height_mm: self.size_mm,
        };
        let background = PanelRect {
            cmyk: QR_PANEL_CMYK,
            offset_x_mm: -quiet_mm,
            offset_y_mm: -quiet_mm,
            width_mm: panel_size_mm,
            height_mm: panel_size_mm,
        };
        Ok((
            element(
                rect,
                ElementContent::Qr {
                    value,
                    caption: None,
                },
                ink,
                Some(background),
            ),
            panel,
        ))
    }
}

fn normalize_prefix(prefix: &mut str) -> Result<(), DesignError> {
    if prefix.len() > 4 || !prefix.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(DesignError::Prefix);
    }
    prefix.make_ascii_uppercase();
    Ok(())
}

fn print_contrast(ink: [f32; 4]) -> Result<f64, DesignError> {
    static TO_SRGB: OnceLock<Option<Arc<TransformF32Executor>>> = OnceLock::new();
    let transform = TO_SRGB
        .get_or_init(|| {
            ColorProfile::new_from_slice(JAPAN_COLOR_2001_COATED)
                .ok()?
                .create_transform_f32(
                    Layout::Rgba,
                    &ColorProfile::new_srgb(),
                    Layout::Rgb,
                    TransformOptions {
                        rendering_intent: RenderingIntent::RelativeColorimetric,
                        ..Default::default()
                    },
                )
                .ok()
        })
        .as_ref()
        .ok_or(DesignError::PrintColorProfile)?;
    let mut ink_rgb = [0.0; 3];
    let mut panel_rgb = [0.0; 3];
    transform
        .transform(&ink, &mut ink_rgb)
        .and_then(|()| transform.transform(&QR_PANEL_CMYK, &mut panel_rgb))
        .map_err(|_| DesignError::PrintColorProfile)?;
    Ok((luminance(panel_rgb) + 0.05) / (luminance(ink_rgb) + 0.05))
}

fn luminance(rgb: [f32; 3]) -> f64 {
    let [r, g, b] = rgb.map(|channel| {
        let srgb = f64::from(channel).clamp(0.0, 1.0);
        if srgb <= 0.04045 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn cmyk(rgb: [u8; 3]) -> [f32; 4] {
    let [r, g, b] = rgb.map(|channel| f32::from(channel) / 255.0);
    let max = r.max(g).max(b);
    if max == 0.0 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        [1.0 - r / max, 1.0 - g / max, 1.0 - b / max, 1.0 - max]
    }
}

fn element(
    rect: RectMm,
    content: ElementContent<'_>,
    cmyk: [f32; 4],
    panel: Option<PanelRect>,
) -> Element<'_> {
    Element {
        content,
        x_mm: rect.x_mm,
        y_mm: rect.y_mm,
        width_mm: rect.width_mm,
        height_mm: rect.height_mm,
        rotation_deg: 0.0,
        cmyk,
        panel,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtworkMedia {
    Png,
    Jpeg,
    Pdf,
}

impl ArtworkMedia {
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Pdf => "application/pdf",
        }
    }
}

/// Checks an upload the way the renderer will read it: size limit, a PNG, JPEG
/// or single-page PDF by its first bytes, and a successful parse. Call this
/// before storing the bytes as private artwork.
pub fn inspect_artwork(bytes: &[u8]) -> Result<ArtworkMedia, DesignError> {
    Artworks::check_size(bytes.len() as u64).map_err(|_| DesignError::Artwork)?;
    let media = if bytes.starts_with(b"%PDF") {
        ArtworkMedia::Pdf
    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        ArtworkMedia::Png
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        ArtworkMedia::Jpeg
    } else {
        return Err(DesignError::Artwork);
    };
    Artwork::from_bytes(Arc::new(bytes.to_vec())).map_err(|_| DesignError::Artwork)?;
    Ok(media)
}

fn load_artwork(
    reference: Option<&mut ArtworkRef>,
    bytes: Option<Vec<u8>>,
) -> Result<Option<(Artwork, ArtworkFit)>, DesignError> {
    let (reference, bytes) = match (reference, bytes) {
        (None, None) => return Ok(None),
        (Some(reference), Some(bytes)) => (reference, bytes),
        _ => return Err(DesignError::Artwork),
    };
    if reference.asset_id.is_empty()
        || Artworks::check_size(bytes.len() as u64).is_err()
        || digest(&bytes) != reference.sha256
    {
        return Err(DesignError::Artwork);
    }
    reference.fit =
        Artworks::resolve_fit(&bytes, Some(reference.fit)).map_err(|_| DesignError::Artwork)?;
    let fit = match reference.fit {
        Fit::Exact => ArtworkFit::Exact,
        Fit::Fit => ArtworkFit::Fit,
        Fit::Fill => ArtworkFit::Fill,
    };
    Ok(Some((Artwork::from_bytes(Arc::new(bytes))?, fit)))
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn digest(bytes: &[u8]) -> Sha256Digest {
    Sha256::digest(bytes).into()
}
