//! The format of generated QR codes: a prefix plus a random part.

use super::alphabet::is_code_text;
use super::{DomainError, QR_TEXT_MAX};

/// The symbols the random part is drawn from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QrCharset {
    /// `0-9A-F`, the default.
    Hex,
    /// `0-9`.
    Digits,
    /// `0-9A-Z` without `I` and `O`, which read like 1 and 0.
    Alphanumeric,
}

impl QrCharset {
    pub(crate) fn symbols(self) -> &'static str {
        match self {
            Self::Hex => "0123456789ABCDEF",
            Self::Digits => "0123456789",
            Self::Alphanumeric => "0123456789ABCDEFGHJKLMNPQRSTUVWXYZ",
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Hex => "hex",
            Self::Digits => "digits",
            Self::Alphanumeric => "alphanumeric",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "hex" => Some(Self::Hex),
            "digits" => Some(Self::Digits),
            "alphanumeric" => Some(Self::Alphanumeric),
            _ => None,
        }
    }
}

/// A valid QR code format: the prefix uses the code alphabet, the random
/// part is 4 to 14 symbols, and the whole text fits in 15 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QrFormat {
    pub(crate) prefix: String,
    pub(crate) charset: QrCharset,
    pub(crate) length: u32,
}

impl QrFormat {
    pub(crate) const LENGTH_MIN: u32 = 4;
    pub(crate) const LENGTH_MAX: u32 = 14;

    pub(crate) fn new(prefix: &str, charset: QrCharset, length: u32) -> Result<Self, DomainError> {
        if !is_code_text(prefix) {
            return Err(DomainError::BadCharacters);
        }
        if !(Self::LENGTH_MIN..=Self::LENGTH_MAX).contains(&length) {
            return Err(DomainError::RandomLength);
        }
        let format = Self {
            prefix: prefix.to_owned(),
            charset,
            length,
        };
        let len = format.text_len();
        if len > QR_TEXT_MAX {
            return Err(DomainError::QrTooLong { len });
        }
        Ok(format)
    }

    /// The length of every code this format makes.
    pub(crate) fn text_len(&self) -> usize {
        self.prefix.chars().count() + self.length as usize
    }

    /// Refuses formats with fewer than ten possible codes per code needed,
    /// so drawing stays fast and codes stay hard to guess.
    pub(crate) fn check_capacity(&self, needed: u32) -> Result<(), DomainError> {
        let symbols = self.charset.symbols().len() as f64;
        let capacity = symbols.powi(self.length as i32);
        if capacity < 10.0 * f64::from(needed) {
            return Err(DomainError::Capacity { needed });
        }
        Ok(())
    }
}
