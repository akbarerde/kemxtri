//! Dataset module: the data printed on each wristband.
//!
//! QR codes (generated, imported or typed in), sequential numbers, a
//! registry that never issues the same generated code twice, and the lock
//! that freezes a wristband after export. `domain` is pure.

// The application layer (next task) is the domain's only user.
#[allow(dead_code, unused_imports)]
mod domain;

/// Module name, also the prefix of every table this module owns.
pub const MODULE: &str = "dataset";
