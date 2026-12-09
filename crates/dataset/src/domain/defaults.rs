//! Defaults derived from the wristband.

use super::column::PREFIX_MAX;

/// The category upper-cased with only `A-Z0-9` kept, cut to 4 characters;
/// empty when nothing is left. For example `VVIP` → `VVIP` and `Day Pass`
/// → `DAYP`.
pub(crate) fn default_prefix(category: &str) -> String {
    category
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        .take(PREFIX_MAX)
        .collect()
}
