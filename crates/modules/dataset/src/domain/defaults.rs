//! The formats a wristband starts with, derived from its category.

use super::{NumberFormat, QrCharset, QrFormat};

/// `P-`, where `P` is the category upper-cased with only `A-Z0-9` kept,
/// cut to 4 characters, or `WB` when nothing is left. For example `VVIP` →
/// `VVIP-` and `Day Pass` → `DAYP-`.
pub(crate) fn default_prefix(category: &str) -> String {
    let mut prefix: String = category
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .take(4)
        .collect();
    if prefix.is_empty() {
        prefix.push_str("WB");
    }
    prefix.push('-');
    prefix
}

/// The prefix, hex, 10 random symbols: at most 15 characters.
pub(crate) fn default_qr_format(category: &str) -> QrFormat {
    QrFormat {
        prefix: default_prefix(category),
        charset: QrCharset::Hex,
        length: 10,
    }
}

/// The prefix, 6 digits, starting at 1: at most 11 characters.
pub(crate) fn default_number_format(category: &str) -> NumberFormat {
    NumberFormat {
        prefix: default_prefix(category),
        digits: 6,
        start: 1,
    }
}
