//! A generation run's ranges and the calendar date of an instant.

/// All rows, only the rows added since the latest run, or printed sheets
/// again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    All,
    NewRows,
    Reprint,
}

impl Scope {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::NewRows => "new_rows",
            Self::Reprint => "reprint",
        }
    }

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw {
            "all" => Some(Self::All),
            "new_rows" => Some(Self::NewRows),
            "reprint" => Some(Self::Reprint),
            _ => None,
        }
    }
}

/// Rows `first_row..=last_row` printed on sheets `first_sheet..=last_sheet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunRange {
    pub(crate) first_row: u32,
    pub(crate) last_row: u32,
    pub(crate) first_sheet: u32,
    pub(crate) last_sheet: u32,
}

impl RunRange {
    /// Both ranges start at 1 or later and are not empty.
    pub(crate) fn check(self) -> bool {
        self.first_row >= 1
            && self.last_row >= self.first_row
            && self.first_sheet >= 1
            && self.last_sheet >= self.first_sheet
    }

    pub(crate) fn sheets(self) -> u32 {
        self.last_sheet - self.first_sheet + 1
    }

    pub(crate) fn rows(self) -> u32 {
        self.last_row - self.first_row + 1
    }
}

/// The runs whose sheets are the printed output, oldest first: the newest
/// `All` run and the `NewRows` runs after it ("New rows only" starts on a
/// new sheet, so these keep their own numbering). Reprints repeat sheets
/// and add none. Without an `All` run, every run that isn't a reprint.
pub(crate) fn printed_layout(runs: &[(Scope, RunRange)]) -> Vec<RunRange> {
    let start = runs
        .iter()
        .rposition(|(scope, _)| *scope == Scope::All)
        .unwrap_or(0);
    runs[start..]
        .iter()
        .filter(|(scope, _)| *scope != Scope::Reprint)
        .map(|(_, range)| *range)
        .collect()
}

/// The rows printed on `sheet` in `layout`, `per_sheet` to a sheet; the
/// latest run that printed it wins.
pub(crate) fn sheet_rows(layout: &[RunRange], sheet: u32, per_sheet: u32) -> Option<(u32, u32)> {
    layout
        .iter()
        .rev()
        .find(|r| r.first_sheet <= sheet && sheet <= r.last_sheet)
        .map(|r| {
            let first = r.first_row + (sheet - r.first_sheet) * per_sheet;
            (first, (first + per_sheet - 1).min(r.last_row))
        })
        .filter(|(first, last)| first <= last)
}

/// `YYYY-MM-DD` of `unix_ms` at `utc_offset_minutes` east of UTC.
pub(crate) fn local_date(unix_ms: i64, utc_offset_minutes: i32) -> String {
    let ms = unix_ms.saturating_add(i64::from(utc_offset_minutes) * 60_000);
    let days = ms.div_euclid(86_400_000);
    // Days since 1970-01-01 to a civil date (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
