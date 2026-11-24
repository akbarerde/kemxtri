//! Why a format, a quantity or a batch of codes is not accepted. The
//! messages are shown to the operator as-is.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DomainError {
    #[error("QR codes can be at most 15 characters. This format makes {len}.")]
    QrTooLong { len: usize },
    #[error("Numbers can be at most 11 characters. This format makes {len}.")]
    NumberTooLong { len: usize },
    #[error("Use only A–Z, 0–9, space and $ % * + - . / : here.")]
    BadCharacters,
    #[error("The random part must be 4 to 14 characters.")]
    RandomLength,
    #[error("Numbers can have 1 to 9 digits.")]
    Digits,
    #[error("The first number must be 0 to 999,999,999.")]
    Start,
    #[error("Numbers up to {last} need {needed} digits.")]
    NumberWidth { last: u64, needed: u32 },
    #[error("This format can't make {needed} unique codes. Make the random part longer.")]
    Capacity { needed: u32 },
    /// Too many draws were already taken: the format is nearly used up.
    #[error("This format can't make {needed} unique codes. Make the random part longer.")]
    Exhausted { needed: u32 },
}
