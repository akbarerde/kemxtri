//! What makes a PDF acceptable as wristband artwork.

use super::DomainError;

/// The facts about a PDF that the rules look at (the domain's own copy of
/// what the engine reports).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArtworkFacts {
    pub(crate) page_count: usize,
    pub(crate) rotation_deg: u16,
    pub(crate) trim_width_mm: f64,
    pub(crate) trim_height_mm: f64,
}

/// The artwork acceptance rules.
pub(crate) struct ArtworkRules;

impl ArtworkRules {
    /// Artwork files are at most 50 MB.
    pub(crate) const MAX_BYTES: u64 = 52_428_800;
    /// The trim box must be the wristband: 225 × 20 mm, within ±0.01 mm.
    pub(crate) const TRIM_WIDTH_MM: f64 = 225.0;
    pub(crate) const TRIM_HEIGHT_MM: f64 = 20.0;
    pub(crate) const TRIM_TOLERANCE_MM: f64 = 0.01;

    /// Checks the size limit alone, before any parsing.
    pub(crate) fn check_size(byte_size: u64) -> Result<(), DomainError> {
        if byte_size > Self::MAX_BYTES {
            Err(DomainError::TooLarge {
                max: Self::MAX_BYTES,
            })
        } else {
            Ok(())
        }
    }

    /// Checks, in order: size, page count, rotation, trim size.
    pub(crate) fn check(facts: &ArtworkFacts, byte_size: u64) -> Result<(), DomainError> {
        Self::check_size(byte_size)?;
        if facts.page_count != 1 {
            return Err(DomainError::PageCount {
                count: facts.page_count,
            });
        }
        if facts.rotation_deg != 0 {
            return Err(DomainError::Rotated);
        }
        let fits =
            |actual: f64, expected: f64| (actual - expected).abs() <= Self::TRIM_TOLERANCE_MM;
        if !fits(facts.trim_width_mm, Self::TRIM_WIDTH_MM)
            || !fits(facts.trim_height_mm, Self::TRIM_HEIGHT_MM)
        {
            return Err(DomainError::TrimSize {
                width_mm: facts.trim_width_mm,
                height_mm: facts.trim_height_mm,
            });
        }
        Ok(())
    }
}

/// The base name of the imported file, 1 to [`FileName::MAX`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileName(String);

impl FileName {
    pub(crate) const MAX: usize = 255;

    /// Keeps only the part after the last `/` or `\`, trimmed.
    pub(crate) fn parse(raw: &str) -> Result<FileName, DomainError> {
        let base = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
        let len = base.chars().count();
        if len == 0 || len > Self::MAX {
            return Err(DomainError::FileName);
        }
        Ok(FileName(base.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
