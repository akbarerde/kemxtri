//! Bundled binary assets. Provenance and checksums: `assets/README.md`.

/// Geist Mono Bold (v1.9.2): QR text and sequential numbers.
pub const GEIST_MONO_BOLD: &[u8] = include_bytes!("../assets/GeistMono-Bold.ttf");

/// Geist Bold (v1.9.2): the sheet's "PAGE. n" label.
pub const GEIST_BOLD: &[u8] = include_bytes!("../assets/Geist-Bold.ttf");

/// Japan Color 2001 Coated: the CMYK space of every page the engine writes.
pub const JAPAN_COLOR_2001_COATED: &[u8] = include_bytes!("../assets/JapanColor2001Coated.icc");
