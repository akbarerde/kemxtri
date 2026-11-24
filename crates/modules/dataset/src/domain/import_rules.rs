//! Checking imported or typed codes before any of them is stored.

use std::collections::HashMap;

use super::QR_TEXT_MAX;
use super::alphabet::is_code_text;

/// Why a row's code can't be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ProblemReason {
    TooLong,
    BadCharacters,
    /// The same code is on an earlier row.
    Repeats {
        first: u32,
    },
    /// Another wristband of this project already has the code.
    UsedInProject,
}

impl ProblemReason {
    /// The reason as shown after the row numbers.
    pub(crate) fn text(self) -> String {
        match self {
            Self::TooLong => "is longer than 15 characters".to_owned(),
            Self::BadCharacters => "has characters a QR code can't hold".to_owned(),
            Self::Repeats { first } => format!("repeats row {first}"),
            Self::UsedInProject => {
                "is already used by another wristband in this project".to_owned()
            }
        }
    }
}

/// The rows that share one problem, in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowProblem {
    pub(crate) reason: ProblemReason,
    pub(crate) rows: Vec<u32>,
}

/// The result of checking a batch: the usable codes in order, and every
/// problem. The batch may be stored only when `problems` is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodeCheck {
    pub(crate) codes: Vec<String>,
    pub(crate) problems: Vec<RowProblem>,
}

/// Checks `rows` of `(row number, trimmed non-empty code)`. A row has at
/// most one problem, the first that applies of: bad characters, too long,
/// a repeat of an earlier row, already used in the project. Problems are
/// grouped per reason in first-seen order.
pub(crate) fn check_codes(
    rows: &[(u32, String)],
    used_in_project: &dyn Fn(&str) -> bool,
) -> CodeCheck {
    let mut first_row: HashMap<&str, u32> = HashMap::with_capacity(rows.len());
    let mut codes = Vec::with_capacity(rows.len());
    let mut problems: Vec<RowProblem> = Vec::new();
    let mut add =
        |reason: ProblemReason, row: u32| match problems.iter_mut().find(|p| p.reason == reason) {
            Some(problem) => problem.rows.push(row),
            None => problems.push(RowProblem {
                reason,
                rows: vec![row],
            }),
        };
    for (row, code) in rows {
        let reason = if !is_code_text(code) {
            Some(ProblemReason::BadCharacters)
        } else if code.chars().count() > QR_TEXT_MAX {
            Some(ProblemReason::TooLong)
        } else if let Some(&first) = first_row.get(code.as_str()) {
            Some(ProblemReason::Repeats { first })
        } else if used_in_project(code) {
            Some(ProblemReason::UsedInProject)
        } else {
            None
        };
        first_row.entry(code.as_str()).or_insert(*row);
        match reason {
            Some(reason) => add(reason, *row),
            None => codes.push(code.clone()),
        }
    }
    CodeCheck { codes, problems }
}
