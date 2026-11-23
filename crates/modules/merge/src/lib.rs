//! Merge module: where the add-on panels go on a wristband.
//!
//! For now only the standard placement presets measured from the reference
//! samples. Per-wristband nudges and the preview use case arrive with the
//! Merge step (M4), together with an application layer and tables.

mod domain;

pub use domain::{AddOns, Placement, SecurityCut, standard_placement};

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "merge";

/// This module's ordered `(version, sql)` schema steps (none yet).
pub fn migrations() -> &'static [(u32, &'static str)] {
    &[]
}
