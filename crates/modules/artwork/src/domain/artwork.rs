use super::DomainError;

/// What an artwork file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArtworkKind {
    Pdf,
    Png,
    Jpeg,
}

impl ArtworkKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Jpeg => "jpeg",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "pdf" => Some(Self::Pdf),
            "png" => Some(Self::Png),
            "jpeg" => Some(Self::Jpeg),
            _ => None,
        }
    }

    /// The asset file extension.
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
}

/// How the artwork goes on the 225 × 20 mm wristband.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// The artwork is that size (or, for an image, those proportions).
    Exact,
    /// Scaled to cover the wristband, centred, the overflow cut.
    Fill,
    /// Scaled so all of it shows, centred, white around it.
    Fit,
}

impl Placement {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Fill => "fill",
            Self::Fit => "fit",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "exact" => Some(Self::Exact),
            "fill" => Some(Self::Fill),
            "fit" => Some(Self::Fit),
            _ => None,
        }
    }
}

/// The facts about a file that the rules look at (the domain's own copy of
/// what the engine reports).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ArtworkFacts {
    Pdf {
        page_count: usize,
        rotation_deg: u16,
        trim_width_mm: f64,
        trim_height_mm: f64,
    },
    Image {
        kind: ArtworkKind,
        width_px: u32,
        height_px: u32,
    },
}

impl ArtworkFacts {
    pub(crate) fn kind(&self) -> ArtworkKind {
        match self {
            Self::Pdf { .. } => ArtworkKind::Pdf,
            Self::Image { kind, .. } => *kind,
        }
    }
}

/// The artwork acceptance rules.
pub(crate) struct ArtworkRules;

impl ArtworkRules {
    /// Artwork files are at most 5 MB.
    pub(crate) const MAX_BYTES: u64 = 5 * 1024 * 1024;
    /// The wristband: 225 × 20 mm. A PDF trim box within ±0.01 mm of it,
    /// or an image within 1% of its proportions, is exact.
    pub(crate) const WIDTH_MM: f64 = 225.0;
    pub(crate) const HEIGHT_MM: f64 = 20.0;
    pub(crate) const TRIM_TOLERANCE_MM: f64 = 0.01;
    pub(crate) const RATIO_TOLERANCE: f64 = 0.01;

    /// Checks the size limit alone, before any parsing.
    pub(crate) fn check_size(byte_size: u64) -> Result<(), DomainError> {
        if byte_size > Self::MAX_BYTES {
            Err(DomainError::TooLarge)
        } else {
            Ok(())
        }
    }

    /// Checks the file and says whether it is exact (no fit needed).
    pub(crate) fn check(facts: &ArtworkFacts, byte_size: u64) -> Result<bool, DomainError> {
        Self::check_size(byte_size)?;
        match *facts {
            ArtworkFacts::Pdf {
                page_count,
                rotation_deg,
                trim_width_mm,
                trim_height_mm,
            } => {
                if page_count != 1 {
                    return Err(DomainError::PageCount { count: page_count });
                }
                if rotation_deg != 0 {
                    return Err(DomainError::Rotated);
                }
                if trim_width_mm <= 0.0 || trim_height_mm <= 0.0 {
                    return Err(DomainError::EmptyPage);
                }
                let fits = |actual: f64, expected: f64| {
                    (actual - expected).abs() <= Self::TRIM_TOLERANCE_MM
                };
                Ok(fits(trim_width_mm, Self::WIDTH_MM) && fits(trim_height_mm, Self::HEIGHT_MM))
            }
            ArtworkFacts::Image {
                width_px,
                height_px,
                ..
            } => {
                if width_px == 0 || height_px == 0 {
                    return Err(DomainError::EmptyPage);
                }
                let ratio = f64::from(width_px) / f64::from(height_px);
                let band = Self::WIDTH_MM / Self::HEIGHT_MM;
                Ok((ratio - band).abs() / band <= Self::RATIO_TOLERANCE)
            }
        }
    }

    /// The fit to store: `Exact` for exact artwork; otherwise the chosen
    /// Fill or Fit, which is then required.
    pub(crate) fn fit(exact: bool, chosen: Option<Placement>) -> Result<Placement, DomainError> {
        if exact {
            return Ok(Placement::Exact);
        }
        match chosen {
            Some(fit @ (Placement::Fill | Placement::Fit)) => Ok(fit),
            _ => Err(DomainError::NeedsFit),
        }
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
