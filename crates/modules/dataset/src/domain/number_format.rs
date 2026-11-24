//! The format of sequential numbers: a prefix plus a zero-padded number.

use super::alphabet::is_code_text;
use super::{DomainError, NUMBER_TEXT_MAX};

/// A valid number format: record *n* reads
/// `prefix + zero-pad(start + n − 1, digits)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NumberFormat {
    pub(crate) prefix: String,
    pub(crate) digits: u32,
    pub(crate) start: u32,
}

impl NumberFormat {
    pub(crate) const DIGITS_MAX: u32 = 9;
    pub(crate) const START_MAX: u32 = 999_999_999;

    pub(crate) fn new(prefix: &str, digits: u32, start: u32) -> Result<Self, DomainError> {
        if !is_code_text(prefix) {
            return Err(DomainError::BadCharacters);
        }
        if !(1..=Self::DIGITS_MAX).contains(&digits) {
            return Err(DomainError::Digits);
        }
        if start > Self::START_MAX {
            return Err(DomainError::Start);
        }
        let len = prefix.chars().count() + digits as usize;
        if len > NUMBER_TEXT_MAX {
            return Err(DomainError::NumberTooLong { len });
        }
        Ok(Self {
            prefix: prefix.to_owned(),
            digits,
            start,
        })
    }

    /// Refuses a quantity whose last number needs more than `digits`
    /// digits (numbers never grow past the format's width).
    pub(crate) fn check_quantity(&self, quantity: u32) -> Result<(), DomainError> {
        let last = u64::from(self.start) + u64::from(quantity.max(1)) - 1;
        let needed = last.to_string().len() as u32;
        if needed > self.digits {
            return Err(DomainError::NumberWidth { last, needed });
        }
        Ok(())
    }

    /// The number text of record `no` (1-based).
    pub(crate) fn text(&self, no: u32) -> String {
        let value = u64::from(self.start) + u64::from(no) - 1;
        format!(
            "{}{:0width$}",
            self.prefix,
            value,
            width = self.digits as usize
        )
    }
}
