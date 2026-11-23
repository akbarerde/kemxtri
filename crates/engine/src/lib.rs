//! KEMXTRI print engine.
//!
//! A pure library with no business rules: it bundles the fonts and the ICC
//! profile, inspects PDFs, encodes QR symbols, turns text into glyph-outline
//! paths, composes CMYK PDFs and rasterizes them for previews. Placement and
//! validation rules live in the modules that use it.

pub mod assets;
pub mod error;
pub mod inspect;
pub mod qr;
pub mod text;

pub use error::EngineError;
