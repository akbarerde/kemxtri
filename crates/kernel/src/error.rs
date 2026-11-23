//! Errors raised by kernel value constructors.

/// An invalid kernel value.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum KernelError {
    /// A CMYK channel is NaN or outside `0.0..=1.0`.
    #[error("color channel {channel} out of range 0..=1: {value}")]
    ColorOutOfRange { channel: char, value: f32 },
    /// A string is not a valid UUID.
    #[error("invalid id: {0}")]
    InvalidId(String),
}
