//! Shared kernel: pure value types used by every KEMXTRI module.
//!
//! No IO and no serialization live here; modules convert at their own
//! boundaries.

pub mod backup_retention;
pub mod clock;
pub mod color;
pub mod error;
pub mod geometry;
pub mod ids;
pub mod message;
pub mod portable;
pub mod units;
pub mod work_calendar;

/// Re-exported for [`define_id!`] expansions in other crates.
pub use uuid;
