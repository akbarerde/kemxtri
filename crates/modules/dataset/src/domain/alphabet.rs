//! The characters a printed code may use: QR alphanumeric mode, which the
//! bundled GeistMono-Bold also covers.

/// Whether `c` may appear in a QR text or a number text.
pub(crate) fn is_code_char(c: char) -> bool {
    c.is_ascii_uppercase()
        || c.is_ascii_digit()
        || matches!(c, ' ' | '$' | '%' | '*' | '+' | '-' | '.' | '/' | ':')
}

/// Whether every character of `text` may appear in a code.
pub(crate) fn is_code_text(text: &str) -> bool {
    text.chars().all(is_code_char)
}
