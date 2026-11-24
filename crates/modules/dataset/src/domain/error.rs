//! Rule violations, with messages readable as-is in the UI.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DomainError {
    #[error("Add at least one column.")]
    NoColumns,
    #[error("Give each column a name.")]
    EmptyName,
    #[error("Column names can be at most 40 characters.")]
    LongName,
    #[error("Column names must be unique.")]
    DuplicateName,
    #[error("At most 20 columns.")]
    TooManyColumns,
    #[error("A prefix has at most 4 letters or digits.")]
    Prefix,
    #[error("Use 4 to 10 hexadecimal characters.")]
    HexLength,
    #[error("Use 1 to 6 digits.")]
    Digits,
    #[error("The first number must be 0 to 999,999.")]
    Start,
    #[error("Numbers up to {last} need {needed} digits.")]
    NumberWidth { last: u64, needed: u32 },
    #[error("This format can't make {rows} unique codes. Use more hexadecimal characters.")]
    Capacity { rows: u32 },
    /// Too many draws were already taken: the format is nearly used up.
    #[error("This format can't make {rows} unique codes. Use more hexadecimal characters.")]
    Exhausted { rows: u32 },
    #[error("Static text uses 1 to 40 letters, digits and spaces.")]
    StaticText,
    #[error("Imported columns come from a file.")]
    ImportedKind,
}
