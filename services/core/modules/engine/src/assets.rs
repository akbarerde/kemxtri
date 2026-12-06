//! Bundled binary assets. Provenance and checksums: `assets/README.md`.

/// Geist Mono Bold (v1.9.2): QR text and sequential numbers.
pub const GEIST_MONO_BOLD: &[u8] = include_bytes!("../assets/GeistMono-Bold.ttf");

/// Geist Bold (v1.9.2): the sheet's "PAGE. n" label.
pub const GEIST_BOLD: &[u8] = include_bytes!("../assets/Geist-Bold.ttf");

/// The sheet frame: `docs/reference/Template.pdf`'s page content without
/// its two "PAGE. 1" labels, resources renamed to `/CS0` and `/GS0`.
pub const SHEET_FRAME: &[u8] = include_bytes!("../assets/sheet-frame.content");

/// Japan Color 2001 Coated: the CMYK space of every page the engine writes.
pub const JAPAN_COLOR_2001_COATED: &[u8] = include_bytes!("../assets/JapanColor2001Coated.icc");
