//! Data columns: what each column holds and how created columns are
//! filled.

use std::collections::HashSet;

use super::DomainError;

/// The most columns Create Data makes.
pub(crate) const MAX_CREATED_COLUMNS: usize = 20;
/// The most characters of a column name.
pub(crate) const NAME_MAX: usize = 40;
/// The most characters of a UID or sequential-number prefix.
pub(crate) const PREFIX_MAX: usize = 4;
/// The most characters of a static text.
pub(crate) const STATIC_MAX: usize = 40;
/// The hexadecimal symbols of a UID's random part.
pub(crate) const HEX: &str = "0123456789ABCDEF";

/// What a column holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ColumnKind {
    /// Prefix, "-" when the prefix is not empty, then `length` random
    /// uppercase hexadecimal characters; unique on this PC.
    Uid { prefix: String, length: u32 },
    /// Prefix, "-" when not empty, then the number `start + no - 1`
    /// zero-padded to `digits`.
    Sequential {
        prefix: String,
        digits: u32,
        start: u32,
    },
    /// The same text on every row.
    Static { value: String },
    /// Cells from an imported file.
    Imported,
}

/// A named column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Column {
    pub(crate) name: String,
    pub(crate) kind: ColumnKind,
}

/// `prefix-`, or nothing for an empty prefix.
pub(crate) fn lead(prefix: &str) -> String {
    if prefix.is_empty() {
        String::new()
    } else {
        format!("{prefix}-")
    }
}

fn check_prefix(prefix: &str) -> Result<(), DomainError> {
    let ok = prefix.chars().count() <= PREFIX_MAX
        && prefix
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if ok { Ok(()) } else { Err(DomainError::Prefix) }
}

impl ColumnKind {
    pub(crate) fn uid(prefix: &str, length: u32) -> Result<Self, DomainError> {
        check_prefix(prefix)?;
        if !(4..=10).contains(&length) {
            return Err(DomainError::HexLength);
        }
        Ok(Self::Uid {
            prefix: prefix.to_owned(),
            length,
        })
    }

    pub(crate) fn sequential(prefix: &str, digits: u32, start: u32) -> Result<Self, DomainError> {
        check_prefix(prefix)?;
        if !(1..=6).contains(&digits) {
            return Err(DomainError::Digits);
        }
        if start > 999_999 {
            return Err(DomainError::Start);
        }
        Ok(Self::Sequential {
            prefix: prefix.to_owned(),
            digits,
            start,
        })
    }

    pub(crate) fn static_text(value: &str) -> Result<Self, DomainError> {
        let count = value.chars().count();
        let ok = (1..=STATIC_MAX).contains(&count)
            && !value.trim().is_empty()
            && value.chars().all(|c| c.is_alphanumeric() || c == ' ');
        if ok {
            Ok(Self::Static {
                value: value.to_owned(),
            })
        } else {
            Err(DomainError::StaticText)
        }
    }

    /// Whether the column can hold `rows` rows: enough UIDs (16^length ≥
    /// 10 × rows) or enough digits for the last number.
    pub(crate) fn check_rows(&self, rows: u32) -> Result<(), DomainError> {
        match self {
            Self::Uid { length, .. } => {
                // Defense in depth for kinds built without the constructors:
                // an out-of-domain length must fail here, not overflow to
                // infinity in the capacity estimate below.
                if *length > 10 {
                    return Err(DomainError::HexLength);
                }
                let combinations = 16_f64.powi(*length as i32);
                if combinations >= 10.0 * f64::from(rows) {
                    Ok(())
                } else {
                    Err(DomainError::Capacity { rows })
                }
            }
            Self::Sequential { digits, start, .. } => {
                if *digits > 6 {
                    return Err(DomainError::Digits);
                }
                let last = u64::from(*start) + u64::from(rows.max(1)) - 1;
                let needed = last.to_string().len() as u32;
                if needed <= *digits {
                    Ok(())
                } else {
                    Err(DomainError::NumberWidth { last, needed })
                }
            }
            Self::Static { .. } | Self::Imported => Ok(()),
        }
    }

    /// The text of row `no` (1-based) for computed kinds; `None` for UIDs
    /// (drawn at random) and imported cells (stored).
    pub(crate) fn computed(&self, no: u32) -> Option<String> {
        match self {
            Self::Sequential {
                prefix,
                digits,
                start,
            } => {
                let n = u64::from(*start) + u64::from(no) - 1;
                Some(format!(
                    "{}{n:0width$}",
                    lead(prefix),
                    width = *digits as usize
                ))
            }
            Self::Static { value } => Some(value.clone()),
            Self::Uid { .. } | Self::Imported => None,
        }
    }
}

/// Trims a column name and checks its length.
pub(crate) fn column_name(raw: &str) -> Result<String, DomainError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(DomainError::EmptyName);
    }
    if name.chars().count() > NAME_MAX {
        return Err(DomainError::LongName);
    }
    Ok(name.to_owned())
}

/// Checks the columns Create Data makes for `rows` rows: at least one, at
/// most [`MAX_CREATED_COLUMNS`], unique names ignoring case, each able to
/// hold the rows.
pub(crate) fn check_created(columns: &[Column], rows: u32) -> Result<(), DomainError> {
    if columns.is_empty() {
        return Err(DomainError::NoColumns);
    }
    if columns.len() > MAX_CREATED_COLUMNS {
        return Err(DomainError::TooManyColumns);
    }
    let mut seen = HashSet::new();
    for column in columns {
        if !seen.insert(column.name.to_lowercase()) {
            return Err(DomainError::DuplicateName);
        }
    }
    for column in columns {
        column.kind.check_rows(rows)?;
    }
    Ok(())
}

/// Column names for an imported table: the header's names (trimmed, cut
/// to [`NAME_MAX`]) or, for empty ones, "Column A", "Column B", …; a name
/// already taken gets " 2", " 3", ….
pub(crate) fn imported_names(header: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    header
        .iter()
        .enumerate()
        .map(|(i, raw)| {
            let trimmed = raw.trim();
            let base: String = if trimmed.is_empty() {
                format!("Column {}", column_letters(i))
            } else {
                trimmed.chars().take(NAME_MAX).collect()
            };
            let mut name = base.clone();
            let mut n = 2;
            while !seen.insert(name.to_lowercase()) {
                let suffix = format!(" {n}");
                let keep = NAME_MAX - suffix.len();
                name = format!("{}{suffix}", base.chars().take(keep).collect::<String>());
                n += 1;
            }
            name
        })
        .collect()
}

/// Spreadsheet column letters: 0 → A, 25 → Z, 26 → AA.
pub(crate) fn column_letters(index: usize) -> String {
    let mut n = index + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push(char::from(b'A' + rem as u8));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}
