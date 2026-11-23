//! Validation failures raised by domain value constructors.

/// A value that breaks a domain rule. `field` names the offending input.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DomainError {
    /// A required text field is empty after trimming.
    #[error("{field} is required")]
    Empty { field: &'static str },
    /// A text field has more than `max` characters.
    #[error("{field} must be at most {max} characters")]
    TooLong { field: &'static str, max: usize },
    /// A number lies outside `min..=max`.
    #[error("{field} must be between {min} and {max}")]
    OutOfRange {
        field: &'static str,
        min: u32,
        max: u32,
    },
    /// A stored or submitted value is not one of the known variants.
    #[error("{field} has an unknown value: {value}")]
    UnknownValue { field: &'static str, value: String },
}
