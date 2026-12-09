//! Facts about a PDF that callers validate against their own rules.

use std::io::Read;
use std::sync::Arc;

use hayro_syntax::object::Rect;
use hayro_syntax::object::dict::keys::TRIM_BOX;
use hayro_syntax::page::{Page, Rotation};
use hayro_syntax::{LoadPdfError, Pdf};

use crate::error::EngineError;

const MM_PER_PT: f64 = 25.4 / 72.0;

/// Total inflated size every FlateDecode stream in an inspected PDF may
/// reach. `Pdf::new` decodes object and xref streams with no limit of its
/// own, so expansion is bounded here first: a small input must not inflate
/// without bound before the caller's own checks ever run.
const MAX_FLATE_INFLATED_BYTES: usize = 64 * 1024 * 1024;
/// How far before a `stream` keyword to look for its dictionary.
const STREAM_DICT_WINDOW: usize = 4096;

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
    bound_flate_expansion(bytes, MAX_FLATE_INFLATED_BYTES)?;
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

/// Rejects when the FlateDecode streams in `bytes` inflate past `max` in
/// total. Streams are the top-level `stream`/`endstream` segments; the
/// segment length comes from the dictionary's `/Length` when it fits the
/// file, else from the closing keyword. Segments that grow past the budget
/// reject; segments that fail to inflate are ignored here and left for the
/// PDF parser to judge.
fn bound_flate_expansion(bytes: &[u8], max: usize) -> Result<(), EngineError> {
    let mut inflated = 0usize;
    let mut pos = 0usize;
    while let Some(found) = find_subslice(&bytes[pos..], b"stream") {
        let keyword = pos + found;
        pos = keyword + b"stream".len();
        // `endstream` contains the keyword too; a real one is preceded by
        // a delimiter, never a letter.
        if keyword > 0 && bytes[keyword - 1].is_ascii_alphabetic() {
            continue;
        }
        let Some(data_start) = stream_data_start(bytes, keyword + b"stream".len()) else {
            continue;
        };
        let dict_start = keyword.saturating_sub(STREAM_DICT_WINDOW);
        let dict = &bytes[dict_start..keyword];
        let Some(segment) = stream_segment(bytes, dict, data_start) else {
            break;
        };
        pos = data_start + segment.len();
        if !has_flate_filter(dict) || !is_zlib(segment) {
            continue;
        }
        inflated = inflate_counted(segment, inflated, max)?;
    }
    Ok(())
}

/// Where a stream's data begins: just past the end-of-line that must follow
/// the `stream` keyword.
fn stream_data_start(bytes: &[u8], after_keyword: usize) -> Option<usize> {
    if bytes[after_keyword..].starts_with(b"\r\n") {
        Some(after_keyword + 2)
    } else if matches!(bytes.get(after_keyword), Some(b'\n' | b'\r')) {
        Some(after_keyword + 1)
    } else {
        None
    }
}

/// The bytes of one stream: its declared `/Length` when that fits inside
/// the file, otherwise everything up to `endstream` (minus the end-of-line
/// that precedes it).
fn stream_segment<'a>(bytes: &'a [u8], dict: &[u8], data_start: usize) -> Option<&'a [u8]> {
    if let Some(length) = declared_length(dict)
        && let Some(end) = data_start.checked_add(length)
    {
        return bytes.get(data_start..end);
    }
    let end = data_start + find_subslice(&bytes[data_start..], b"endstream")?;
    let mut segment = &bytes[data_start..end];
    if segment.ends_with(b"\r\n") {
        segment = &segment[..segment.len() - 2];
    } else if matches!(segment.last(), Some(b'\n' | b'\r')) {
        segment = &segment[..segment.len() - 1];
    }
    Some(segment)
}

/// The last `/Length` value in a stream dictionary window.
fn declared_length(dict: &[u8]) -> Option<usize> {
    let mut length = None;
    let mut pos = 0usize;
    while let Some(found) = find_subslice(&dict[pos..], b"/Length") {
        let start = pos + found;
        pos = start + b"/Length".len();
        // `/Length1` is a different key (decoded stream sizes).
        if matches!(dict.get(pos), Some(b) if b.is_ascii_alphanumeric()) {
            continue;
        }
        let mut end = pos;
        while matches!(dict.get(end), Some(b' ' | b'\t' | b'\r' | b'\n' | 0 | 0x0c)) {
            end += 1;
        }
        let digits_start = end;
        while matches!(dict.get(end), Some(b) if b.is_ascii_digit()) {
            end += 1;
        }
        if end > digits_start
            && let Some(value) = std::str::from_utf8(&dict[digits_start..end])
                .ok()
                .and_then(|text| text.parse::<usize>().ok())
        {
            length = Some(value);
        }
    }
    length
}

/// Whether a stream dictionary names FlateDecode (`/FlateDecode`, or the
/// `/Fl` abbreviation as a whole name).
fn has_flate_filter(dict: &[u8]) -> bool {
    if find_subslice(dict, b"/FlateDecode").is_some() {
        return true;
    }
    let mut pos = 0usize;
    while let Some(found) = find_subslice(&dict[pos..], b"/Fl") {
        let after = pos + found + 3;
        pos = after;
        if !matches!(dict.get(after), Some(b) if b.is_ascii_alphanumeric()) {
            return true;
        }
    }
    false
}

/// Whether `segment` starts with a zlib header (what FlateDecode stores).
fn is_zlib(segment: &[u8]) -> bool {
    let Some((&first, &second)) = segment.first().zip(segment.get(1)) else {
        return false;
    };
    (first & 0x0f) == 8
        && (first >> 4) <= 7
        && (usize::from(first) * 256 + usize::from(second)) % 31 == 0
}

/// Inflates `segment` counting produced bytes without keeping them.
/// Decode failures end the count quietly (the parser will reject the file);
/// producing more than the remaining budget is the error this exists for.
fn inflate_counted(segment: &[u8], total: usize, max: usize) -> Result<usize, EngineError> {
    let mut decoder = flate2::read::ZlibDecoder::new(segment);
    let mut chunk = [0u8; 32 * 1024];
    let mut total = total;
    loop {
        match decoder.read(&mut chunk) {
            Ok(0) => break,
            Ok(produced) => {
                total += produced;
                if total > max {
                    return Err(EngineError::UnreadablePdf);
                }
            }
            Err(_) => break,
        }
    }
    Ok(total)
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf_with_stream(dict_extra: &[u8], data: &[u8]) -> Vec<u8> {
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.7\n1 0 obj\n<< /Length ");
        pdf.extend_from_slice(data.len().to_string().as_bytes());
        pdf.extend_from_slice(dict_extra);
        pdf.extend_from_slice(b" >>\nstream\n");
        pdf.extend_from_slice(data);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");
        pdf
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
    }

    #[test]
    fn flate_bomb_is_rejected() {
        let pdf = pdf_with_stream(b" /Filter /FlateDecode", &zlib(&vec![0u8; 4096]));
        assert_eq!(
            bound_flate_expansion(&pdf, 1024),
            Err(EngineError::UnreadablePdf)
        );
    }

    #[test]
    fn small_flate_stream_passes() {
        let pdf = pdf_with_stream(b" /Filter /FlateDecode", &zlib(b"page content"));
        assert_eq!(bound_flate_expansion(&pdf, 1024), Ok(()));
    }

    #[test]
    fn abbreviation_filter_is_bounded_too() {
        let pdf = pdf_with_stream(b" /F /Fl", &zlib(&vec![7u8; 4096]));
        assert_eq!(
            bound_flate_expansion(&pdf, 1024),
            Err(EngineError::UnreadablePdf)
        );
    }

    #[test]
    fn unfiltered_stream_is_not_inflated() {
        let pdf = pdf_with_stream(b"", b"stream endstream stream");
        assert_eq!(bound_flate_expansion(&pdf, 16), Ok(()));
    }

    #[test]
    fn corrupt_flate_is_left_to_the_parser() {
        let pdf = pdf_with_stream(
            b" /Filter /FlateDecode",
            &[0x78, 0x9c, 0xff, 0xff, 0xff, 0xff],
        );
        assert_eq!(bound_flate_expansion(&pdf, 1024), Ok(()));
    }
}
