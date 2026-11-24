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

/// The data bits `encode` puts in the symbol, at the smallest version: one
/// alphanumeric segment at Version 1 when it fits, otherwise the
/// `qrcode` crate's automatic segments.
fn data_bits(text: &str) -> Result<Bits, EngineError> {
    if !text.is_empty() && text.chars().all(|c| ALPHANUMERIC.contains(c)) {
        let mut bits = Bits::new(Version::Normal(1));
        let fits = bits
            .push_alphanumeric_data(text.as_bytes())
            .and_then(|()| bits.push_terminator(EcLevel::Q))
            .is_ok();
        if fits {
            return Ok(bits);
        }
    }
    qrcode::bits::encode_auto(text.as_bytes(), EcLevel::Q)
        .map_err(|_| EngineError::QrTooDense { version: 41 })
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
        let bits = data_bits(text)?;
        let code = QrCode::with_bits(bits, EcLevel::Q)
            .map_err(|_| EngineError::QrTooDense { version: 41 })?;
        Ok(QrSymbol {
            modules: code.width(),
            dark: code
                .to_colors()
                .into_iter()
                .map(|c| c == Color::Dark)
                .collect(),
        })
    }

    /// The modules per side [`QrSymbol::encode`] gives `text`, without
    /// building the symbol (no mask selection, so far quicker).
    pub fn modules_for(text: &str) -> Result<usize, EngineError> {
        match data_bits(text)?.version() {
            Version::Normal(version) => Ok(17 + 4 * version as usize),
            Version::Micro(_) => Err(EngineError::QrTooDense { version: 41 }),
        }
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
