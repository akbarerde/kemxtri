//! Artwork ready to be embedded: page 1 of a PDF, or a PNG or JPEG image,
//! and how it is placed on the 225 × 20 mm wristband.

use std::io::Cursor;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use hayro_syntax::Pdf;
use hayro_syntax::page::Rotation;

use crate::error::EngineError;
use crate::inspect::{load, trim_box};
use crate::layout::{WRISTBAND_HEIGHT, WRISTBAND_WIDTH};

/// Points per millimetre.
const PT_PER_MM: f64 = 72.0 / 25.4;

/// A new id for an artwork, unique in this process.
fn next_uid() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Page 1 of an artwork PDF, plus where its trim box sits inside the crop
/// box (which is what an embedded page's XObject shows).
pub struct ArtworkPdf {
    pub(crate) uid: u64,
    pub(crate) pdf: Pdf,
    /// Trim box origin minus crop box origin, in points.
    pub(crate) trim_offset_pt: (f64, f64),
    /// Trim box width and height, in points.
    pub(crate) trim_size_pt: (f64, f64),
}

impl ArtworkPdf {
    /// Parses `bytes`, re-applying the artwork rules at this boundary too:
    /// stored bytes are trusted only as far as they still satisfy them
    /// (at most 5 MB, exactly one page, unrotated).
    pub fn from_bytes(bytes: Arc<Vec<u8>>) -> Result<ArtworkPdf, EngineError> {
        if bytes.len() > 5 * 1024 * 1024 {
            return Err(EngineError::ArtworkTooLarge);
        }
        let pdf = load(bytes)?;
        let (trim_offset_pt, trim_size_pt) = {
            let pages = pdf.pages();
            let page = pages.first().ok_or(EngineError::NoPages)?;
            if pages.len() > 1 {
                return Err(EngineError::TooManyPages);
            }
            if !matches!(page.rotation(), Rotation::None) {
                return Err(EngineError::RotatedPdf);
            }
            let crop = page.intersected_crop_box();
            let trim = trim_box(page);
            (
                (trim.x0 - crop.x0, trim.y0 - crop.y0),
                (trim.x1 - trim.x0, trim.y1 - trim.y0),
            )
        };
        Ok(ArtworkPdf {
            uid: next_uid(),
            pdf,
            trim_offset_pt,
            trim_size_pt,
        })
    }
}

/// The kind of an image artwork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Jpeg,
}

/// What the artwork rules need to know about an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageFacts {
    pub kind: ImageKind,
    pub width_px: u32,
    pub height_px: u32,
}

/// The pixels of an image artwork, as they go into the PDF.
pub(crate) enum ImageData {
    /// JPEG bytes, embedded as they are (DCTDecode).
    Jpeg {
        bytes: Arc<Vec<u8>>,
        /// 1 (gray), 3 (RGB) or 4 (CMYK).
        components: u8,
        /// Adobe (Photoshop) CMYK JPEGs store inverted values.
        inverted: bool,
    },
    /// 8-bit samples (gray or RGB) and an optional 8-bit alpha channel.
    Raw {
        samples: Vec<u8>,
        components: u8,
        alpha: Option<Vec<u8>>,
    },
}

/// A decoded PNG or a parsed JPEG.
pub struct ArtworkImage {
    pub(crate) uid: u64,
    pub(crate) width_px: u32,
    pub(crate) height_px: u32,
    pub(crate) data: ImageData,
}

/// Artwork of either kind.
pub enum Artwork {
    Pdf(ArtworkPdf),
    Image(ArtworkImage),
}

impl Artwork {
    /// Parses `bytes` as a PDF, PNG or JPEG, by their first bytes.
    pub fn from_bytes(bytes: Arc<Vec<u8>>) -> Result<Artwork, EngineError> {
        if bytes.starts_with(b"%PDF") {
            return Ok(Artwork::Pdf(ArtworkPdf::from_bytes(bytes)?));
        }
        if bytes.starts_with(PNG_SIGNATURE) {
            return Ok(Artwork::Image(decode_png(&bytes)?));
        }
        if bytes.starts_with(&[0xFF, 0xD8]) {
            let header = jpeg_header(&bytes)?;
            if header.rotated() {
                return Err(EngineError::RotatedImage);
            }
            // Same strict decode and decoded-size cap as at import inspect:
            // stored bytes must still satisfy them, header fields alone
            // are not trusted.
            check_jpeg_pixels(&bytes, &header)?;
            return Ok(Artwork::Image(ArtworkImage {
                uid: next_uid(),
                width_px: header.width,
                height_px: header.height,
                data: ImageData::Jpeg {
                    bytes,
                    components: header.components,
                    inverted: header.adobe && header.components == 4,
                },
            }));
        }
        Err(EngineError::UnsupportedArtwork)
    }

    /// Unique to this artwork in this process: what a document reuses
    /// its embedded copy by.
    pub(crate) fn uid(&self) -> u64 {
        match self {
            Artwork::Pdf(pdf) => pdf.uid,
            Artwork::Image(image) => image.uid,
        }
    }

    /// Width and height in any one unit (points for a PDF's trim box,
    /// pixels for an image): only their ratio and scale matter.
    fn natural_size(&self) -> (f64, f64) {
        match self {
            Artwork::Pdf(pdf) => pdf.trim_size_pt,
            Artwork::Image(image) => (f64::from(image.width_px), f64::from(image.height_px)),
        }
    }
}

/// How artwork of another size goes on the wristband.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtworkFit {
    /// Stretched onto exactly 225 × 20 mm (the artwork already is that size,
    /// or an image of those proportions within 1%).
    Exact,
    /// Scaled proportionally to cover the wristband, centred, overflow cut.
    Fill,
    /// Scaled proportionally so all of it shows, centred, white around it.
    Fit,
}

/// Artwork and its fit.
#[derive(Clone, Copy)]
pub struct PlacedArtwork<'a> {
    pub artwork: &'a Artwork,
    pub fit: ArtworkFit,
}

/// Where the artwork's natural box lands on the wristband, in points:
/// `(scale_x, scale_y, offset_x, offset_y)` from natural units.
pub(crate) fn placement(placed: &PlacedArtwork<'_>) -> (f64, f64, f64, f64) {
    let (w, h) = placed.artwork.natural_size();
    let band_w = WRISTBAND_WIDTH * PT_PER_MM;
    let band_h = WRISTBAND_HEIGHT * PT_PER_MM;
    let (sx, sy) = match placed.fit {
        // A PDF trim box is already 225 × 20 mm (± 0.01): placed unscaled,
        // as the reference geometry was measured.
        ArtworkFit::Exact if matches!(placed.artwork, Artwork::Pdf(_)) => (1.0, 1.0),
        ArtworkFit::Exact => (band_w / w, band_h / h),
        ArtworkFit::Fill => {
            let s = (band_w / w).max(band_h / h);
            (s, s)
        }
        ArtworkFit::Fit => {
            let s = (band_w / w).min(band_h / h);
            (s, s)
        }
    };
    (sx, sy, (band_w - w * sx) / 2.0, (band_h - h * sy) / 2.0)
}

const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The kind and pixel size of a PNG or JPEG. Both are decoded in full, so a
/// broken one or one too large to place is refused here (a JPEG's pixels
/// are then embedded as they are). A JPEG that is shown turned or mirrored
/// (EXIF orientation) is refused: it would print other than it looks.
pub fn inspect_image(bytes: &[u8]) -> Result<ImageFacts, EngineError> {
    if bytes.starts_with(PNG_SIGNATURE) {
        let image = decode_png(bytes)?;
        return Ok(ImageFacts {
            kind: ImageKind::Png,
            width_px: image.width_px,
            height_px: image.height_px,
        });
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let header = jpeg_header(bytes)?;
        if header.rotated() {
            return Err(EngineError::RotatedImage);
        }
        check_jpeg_pixels(bytes, &header)?;
        return Ok(ImageFacts {
            kind: ImageKind::Jpeg,
            width_px: header.width,
            height_px: header.height,
        });
    }
    Err(EngineError::UnsupportedArtwork)
}

/// The most a PNG may take decoded (8-bit samples): a 5 MB file of one
/// colour could otherwise unpack to gigabytes.
const MAX_DECODED_BYTES: usize = 64 * 1024 * 1024;

fn decode_png(bytes: &[u8]) -> Result<ArtworkImage, EngineError> {
    let bad = |e: png::DecodingError| match e {
        png::DecodingError::LimitsExceeded => EngineError::ImageTooLarge,
        e => EngineError::UnreadableImage(e.to_string()),
    };
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(bad)?;
    let size = reader
        .output_buffer_size()
        .filter(|&size| size <= MAX_DECODED_BYTES)
        .ok_or(EngineError::ImageTooLarge)?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(bad)?;
    let (width, height) = (frame.width, frame.height);
    let pixels = width as usize * height as usize;
    let (components, has_alpha) = match frame.color_type {
        png::ColorType::Grayscale => (1, false),
        png::ColorType::GrayscaleAlpha => (1, true),
        png::ColorType::Rgb => (3, false),
        png::ColorType::Rgba => (3, true),
        png::ColorType::Indexed => {
            return Err(EngineError::UnreadableImage(
                "palette images must be expanded".into(),
            ));
        }
    };
    let stride = usize::from(components) + usize::from(has_alpha);
    // Rows may be padded: copy pixel by pixel from each line.
    let mut samples = Vec::with_capacity(pixels * usize::from(components));
    let mut alpha = has_alpha.then(|| Vec::with_capacity(pixels));
    for row in buffer.chunks(frame.line_size).take(height as usize) {
        for pixel in row[..width as usize * stride].chunks_exact(stride) {
            samples.extend_from_slice(&pixel[..usize::from(components)]);
            if let Some(alpha) = alpha.as_mut() {
                alpha.push(pixel[stride - 1]);
            }
        }
    }
    // A fully opaque alpha channel is dropped.
    if alpha.as_ref().is_some_and(|a| a.iter().all(|&v| v == 255)) {
        alpha = None;
    }
    Ok(ArtworkImage {
        uid: next_uid(),
        width_px: width,
        height_px: height,
        data: ImageData::Raw {
            samples,
            components,
            alpha,
        },
    })
}

struct JpegHeader {
    width: u32,
    height: u32,
    components: u8,
    adobe: bool,
    /// EXIF orientation, when the file has one.
    orientation: Option<u16>,
}

impl JpegHeader {
    /// Orientations 2 to 8 turn or mirror the stored pixels for display.
    fn rotated(&self) -> bool {
        matches!(self.orientation, Some(2..=8))
    }
}

/// Decodes every pixel (strictly: damaged data is an error, not grey), so a
/// broken JPEG is refused before it reaches print.
fn check_jpeg_pixels(bytes: &[u8], header: &JpegHeader) -> Result<(), EngineError> {
    let decoded = header.width as usize * header.height as usize * usize::from(header.components);
    if decoded > MAX_DECODED_BYTES {
        return Err(EngineError::ImageTooLarge);
    }
    let options = zune_jpeg::zune_core::options::DecoderOptions::default()
        .set_strict_mode(true)
        .set_max_width(usize::from(u16::MAX))
        .set_max_height(usize::from(u16::MAX));
    zune_jpeg::JpegDecoder::new_with_options(Cursor::new(bytes), options)
        .decode()
        .map(|_| ())
        .map_err(|e| EngineError::UnreadableImage(format!("{e:?}")))
}

/// The orientation (tag 0x0112 in IFD0) of an EXIF TIFF block, either byte
/// order.
fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |i: usize| {
        let b = tiff.get(i..i + 2)?;
        Some(if big {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        })
    };
    let u32_at = |i: usize| {
        let b = tiff.get(i..i + 4)?;
        let bytes = [b[0], b[1], b[2], b[3]];
        Some(if big {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    };
    if u16_at(2)? != 42 {
        return None;
    }
    let ifd = usize::try_from(u32_at(4)?).ok()?;
    let count = usize::from(u16_at(ifd)?);
    // SHORT (type 3), one value, kept in the first two bytes of the field.
    (0..count).find_map(|n| {
        let entry = ifd + 2 + n * 12;
        (u16_at(entry)? == 0x0112 && u16_at(entry + 2)? == 3)
            .then(|| u16_at(entry + 8))
            .flatten()
    })
}

/// Reads the frame header (size, components) and whether an Adobe APP14
/// segment is present, stopping at the first scan.
fn jpeg_header(bytes: &[u8]) -> Result<JpegHeader, EngineError> {
    let bad = |why: &str| EngineError::UnreadableImage(why.to_owned());
    let mut i = 2;
    let mut adobe = false;
    let mut orientation = None;
    let mut frame = None;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return Err(bad("a JPEG marker is missing"));
        }
        let marker = bytes[i + 1];
        if marker == 0xFF {
            i += 1; // fill byte
            continue;
        }
        if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            i += 2;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
        let segment = bytes
            .get(i + 4..i + 2 + length)
            .ok_or_else(|| bad("a JPEG segment is cut short"))?;
        match marker {
            0xEE if segment.starts_with(b"Adobe") => adobe = true,
            0xE1 if segment.starts_with(b"Exif\0\0") && orientation.is_none() => {
                orientation = exif_orientation(&segment[6..]);
            }
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                // A second frame header (of any SOF flavour) would let this
                // parser and the strict decoder disagree on the frame size.
                if frame.is_some() {
                    return Err(bad("duplicate JPEG frame header"));
                }
                if segment.len() < 6 {
                    return Err(bad("the JPEG frame header is cut short"));
                }
                let height = u32::from(u16::from_be_bytes([segment[1], segment[2]]));
                let width = u32::from(u16::from_be_bytes([segment[3], segment[4]]));
                frame = Some((width, height, segment[5]));
            }
            0xDA => break,
            _ => {}
        }
        i += 2 + length;
    }
    let (width, height, components) = frame.ok_or_else(|| bad("no JPEG frame header"))?;
    if width == 0 || height == 0 || !matches!(components, 1 | 3 | 4) {
        return Err(bad("unsupported JPEG frame"));
    }
    Ok(JpegHeader {
        width,
        height,
        components,
        adobe,
        orientation,
    })
}
