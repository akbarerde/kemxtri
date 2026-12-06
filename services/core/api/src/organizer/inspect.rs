//! Content inspection for organizer proofs (F02-02).
//!
//! The upload adapter checks size, declared type and a complete file envelope. This
//! goes further on the exact bytes: an image must decode in full, and a PDF must not
//! carry script, launch, form-submit or embedded-file actions. A file it cannot
//! read is refused, never accepted unseen.

use std::io::Cursor;

use super::documents::{DocumentMedia, InspectionError};

/// The most a decoded image may take (8-bit samples), so a small file of one colour
/// cannot unpack to gigabytes.
const MAX_DECODED_BYTES: usize = 64 * 1024 * 1024;
/// A JPEG keeps more working buffers while it decodes, so its frame gets less room
/// (96 MiB of RGB is about 32 megapixels, above a current phone camera document scan).
const MAX_JPEG_DECODED_BYTES: usize = 96 * 1024 * 1024;
const MAX_JPEG_SIDE: usize = 12_000;

/// PDF names that run something, open something else, or hide the page content.
const PDF_ACTIVE_NAMES: [&[u8]; 12] = [
    b"/JavaScript",
    b"/JS",
    b"/OpenAction",
    b"/AA",
    b"/Launch",
    b"/EmbeddedFile",
    b"/RichMedia",
    b"/XFA",
    b"/SubmitForm",
    b"/ImportData",
    b"/GoToR",
    b"/Encrypt",
];

pub fn inspect(media: DocumentMedia, bytes: &[u8]) -> Result<(), InspectionError> {
    match media {
        DocumentMedia::Png => png(bytes),
        DocumentMedia::Jpeg => jpeg(bytes),
        DocumentMedia::Pdf => pdf(bytes),
    }
}

fn png(bytes: &[u8]) -> Result<(), InspectionError> {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|_| InspectionError::Rejected)?;
    let size = reader
        .output_buffer_size()
        .filter(|&size| size <= MAX_DECODED_BYTES)
        .ok_or(InspectionError::Rejected)?;
    reader
        .next_frame(&mut vec![0; size])
        .map(|_| ())
        .map_err(|_| InspectionError::Rejected)
}

fn jpeg(bytes: &[u8]) -> Result<(), InspectionError> {
    let options = zune_jpeg::zune_core::options::DecoderOptions::default()
        .set_strict_mode(true)
        .set_max_width(MAX_JPEG_SIDE)
        .set_max_height(MAX_JPEG_SIDE);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(Cursor::new(bytes), options);
    // Read the header first: the size of the decoded frame is known from it, and a
    // small file of one colour must not be allowed to unpack to gigabytes.
    decoder
        .decode_headers()
        .map_err(|_| InspectionError::Rejected)?;
    decoder
        .output_buffer_size()
        .filter(|&size| size <= MAX_JPEG_DECODED_BYTES)
        .ok_or(InspectionError::Rejected)?;
    decoder
        .decode()
        .map(|_| ())
        .map_err(|_| InspectionError::Rejected)
}

/// True when `name` occurs as a whole PDF name, not as the start of a longer one
/// (`/JS` inside `/JSON`).
fn has_name(bytes: &[u8], name: &[u8]) -> bool {
    bytes.windows(name.len()).enumerate().any(|(at, window)| {
        window == name
            && bytes.get(at + name.len()).is_none_or(|next| {
                !(next.is_ascii_alphanumeric() || matches!(next, b'_' | b'-' | b'.' | b'#'))
            })
    })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The PDF with every `stream ... endstream` body removed, so compressed image data
/// cannot match a name by chance. A `stream` that never ends is not a PDF to trust.
fn outside_streams(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut kept = Vec::with_capacity(bytes.len().min(64 * 1024));
    let mut rest = bytes;
    while let Some(start) = stream_keyword(rest) {
        kept.extend_from_slice(&rest[..start]);
        rest = &rest[start + 6..];
        rest = &rest[find(rest, b"endstream")? + 9..];
    }
    kept.extend_from_slice(rest);
    Some(kept)
}

/// The offset of the next `stream` keyword that opens a stream body: it follows the
/// end of an object dictionary (`>>`, then optional white space) and ends its line.
/// The word inside a comment, a string or a name does not open one, so it cannot be
/// used to hide the text that follows it.
fn stream_keyword(bytes: &[u8]) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = find(&bytes[from..], b"stream").map(|found| found + from) {
        let before = bytes[..at]
            .iter()
            .rev()
            .skip_while(|b| b.is_ascii_whitespace())
            .take(2)
            .collect::<Vec<_>>();
        let opens = before == [&b'>', &b'>']
            && matches!(bytes.get(at + 6), Some(b'\n' | b'\r'))
            && !bytes[..at].ends_with(b"end");
        if opens {
            return Some(at);
        }
        from = at + 6;
    }
    None
}

/// A name written with `#xx` escapes is how an action hides from a plain search.
fn has_escaped_name(bytes: &[u8]) -> bool {
    bytes.split(|&b| b == b'/').skip(1).any(|part| {
        part.iter()
            .take_while(|b| !b.is_ascii_whitespace() && !b"()<>[]{}%".contains(b))
            .any(|&b| b == b'#')
    })
}

/// A structural first filter. It reads the objects outside streams, so active content
/// kept in a compressed object stream is not seen here. Malware scanning of the stored
/// copy covers that and belongs to the deployment (G-VPS).
fn pdf(bytes: &[u8]) -> Result<(), InspectionError> {
    let text = outside_streams(bytes).ok_or(InspectionError::Rejected)?;
    if !has_name(&text, b"/Type")
        || find(&text, b"startxref").is_none()
        || has_escaped_name(&text)
        || PDF_ACTIVE_NAMES.iter().any(|name| has_name(&text, name))
    {
        return Err(InspectionError::Rejected);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pdf_with(extra: &str) -> Vec<u8> {
        format!(
            "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R {extra} >>\nendobj\nxref\n0 1\ntrailer\n<< /Root 1 0 R >>\nstartxref\n9\n%%EOF\n"
        )
        .into_bytes()
    }

    #[test]
    fn a_plain_pdf_passes_and_active_content_does_not() {
        assert_eq!(pdf(&pdf_with("")), Ok(()));
        assert_eq!(pdf(&pdf_with("/Title (JSON)")), Ok(()));
        for extra in [
            "/OpenAction 3 0 R",
            "/AA << >>",
            "/Names << /JavaScript 4 0 R >>",
            "/S /Launch",
            "/Encrypt 5 0 R",
            "/Names << /Embedded#46ile 1 0 R >>",
            "/Names << /JavaScript 4 0 R >>
stream
abc",
        ] {
            assert_eq!(
                pdf(&pdf_with(extra)),
                Err(InspectionError::Rejected),
                "{extra}"
            );
        }
        assert_eq!(pdf(b"%PDF-1.4\n%%EOF"), Err(InspectionError::Rejected));
    }

    #[test]
    fn the_word_stream_outside_a_stream_does_not_hide_what_follows() {
        for hide in ["%stream\n", "/Title (stream\n) ", "/Note /stream\n"] {
            let mut file = pdf_with(&format!("{hide} /OpenAction 3 0 R"));
            file.extend_from_slice(b"endstream\n");
            assert_eq!(pdf(&file), Err(InspectionError::Rejected), "{hide}");
        }
        // A real stream body is still skipped, even when its bytes look like a name.
        let mut file = pdf_with("");
        file.extend_from_slice(b"<< /Length 12 >>\nstream\n/OpenAction \nendstream\n");
        assert_eq!(pdf(&file), Ok(()));
    }

    #[test]
    fn images_must_decode_in_full() {
        let png_ok =
            include_bytes!("../../../../../tests/contract/fixtures/f01-10/onboarding-pixel.png");
        assert_eq!(png(png_ok), Ok(()));
        assert_eq!(
            png(&png_ok[..png_ok.len() - 20]),
            Err(InspectionError::Rejected)
        );
        assert_eq!(jpeg(b"\xff\xd8\xff\xd9"), Err(InspectionError::Rejected));
    }
}
