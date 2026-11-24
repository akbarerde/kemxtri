//! KEMXTRI print engine.
//!
//! A pure library with no business rules: it bundles the fonts and the ICC
//! profile, inspects PDFs, encodes QR symbols, turns text into glyph-outline
//! paths, composes CMYK PDFs and rasterizes them for previews. Placement and
//! validation rules live in the modules that use it.

pub mod artwork;
pub mod assets;
pub mod element;
pub mod error;
pub mod inspect;
pub mod layout;
pub mod pdf;
pub mod qr;
pub mod raster;
pub mod sheet;
pub mod text;
pub mod wristband;

pub use error::EngineError;
