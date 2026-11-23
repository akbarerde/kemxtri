//! QR symbols as a module matrix (drawn as vectors by the composer).

use qrcode::{Color, EcLevel, QrCode, Version};

use crate::error::EngineError;

/// A Version 1 QR symbol at error-correction level Q.
#[derive(Debug, Clone, PartialEq)]
pub struct QrSymbol {
    modules: usize,
    dark: Vec<bool>,
}

impl QrSymbol {
    /// Encodes `text` (mode chosen automatically). Anything that would not be
    /// Version 1 is rejected, so modules always stay 16/21 mm wide in the
    /// panel.
    pub fn encode(text: &str) -> Result<QrSymbol, EngineError> {
        let code = QrCode::with_error_correction_level(text, EcLevel::Q)
            .map_err(|_| EngineError::QrTooDense { version: 41 })?;
        match code.version() {
            Version::Normal(1) => {}
            Version::Normal(version) | Version::Micro(version) => {
                return Err(EngineError::QrTooDense { version });
            }
        }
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
