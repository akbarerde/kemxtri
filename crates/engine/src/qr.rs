//! QR symbols as a module matrix (drawn as vectors by the composer).

use qrcode::bits::Bits;
use qrcode::{Color, EcLevel, QrCode, Version};

use crate::error::EngineError;

/// The QR alphanumeric character set.
const ALPHANUMERIC: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

/// A QR symbol at error-correction level Q, at the smallest version that
/// holds the text.
#[derive(Debug, Clone, PartialEq)]
pub struct QrSymbol {
    modules: usize,
    dark: Vec<bool>,
}

impl QrSymbol {
    /// Encodes `text` at the smallest version; fails only when no version
    /// (up to 40) holds it.
    ///
    /// Alphanumeric text is encoded as one alphanumeric segment first: the
    /// `qrcode` crate's segment optimizer can split digit runs into costlier
    /// segments (e.g. `VVIP-98798254A3` → 106 bits) and miss Version 1, which
    /// a single segment (96 bits) fits. Other text uses automatic modes.
    pub fn encode(text: &str) -> Result<QrSymbol, EngineError> {
        let single = (!text.is_empty() && text.chars().all(|c| ALPHANUMERIC.contains(c)))
            .then(|| {
                let mut bits = Bits::new(Version::Normal(1));
                bits.push_alphanumeric_data(text.as_bytes())
                    .and_then(|()| bits.push_terminator(EcLevel::Q))
                    .and_then(|()| QrCode::with_bits(bits, EcLevel::Q))
                    .ok()
            })
            .flatten();
        let code = match single {
            Some(code) => code,
            None => QrCode::with_error_correction_level(text, EcLevel::Q)
                .map_err(|_| EngineError::QrTooDense { version: 41 })?,
        };
        Ok(QrSymbol {
            modules: code.width(),
            dark: code
                .to_colors()
                .into_iter()
                .map(|c| c == Color::Dark)
                .collect(),
        })
    }

    /// Modules per side (21 for Version 1).
    pub fn modules(&self) -> usize {
        self.modules
    }

    /// Whether the module at `row`, `col` (0-based, from the top-left) is dark.
    pub fn is_dark(&self, row: usize, col: usize) -> bool {
        row < self.modules && col < self.modules && self.dark[row * self.modules + col]
    }
}
