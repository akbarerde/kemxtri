//! Pure rules: a run's ranges, and calendar days.

mod run;

pub(crate) use run::{RunRange, Scope, local_date, printed_layout, sheet_rows};
