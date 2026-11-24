//! Read models and use cases that span modules. Modules never depend on
//! each other; they meet only here, through their public APIs.

pub mod cascade;
pub mod dashboard;
pub mod dataset;
pub mod preview;
pub mod wristband;
