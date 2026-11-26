//! Why a layout is refused. `n` is the element's number, from 1.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DomainError {
    #[error("A layout can have at most 20 elements.")]
    TooMany,
    #[error("Element {n}: the id is missing or repeated.")]
    Id { n: usize },
    #[error("Element {n}: the group id is invalid.")]
    Group { n: usize },
    #[error("Element {n}: choose a source column.")]
    Column { n: usize },
    #[error("Element {n}: QR codes must be 8 to 20 mm.")]
    QrSize { n: usize },
    #[error("Element {n}: the box must be 1 to 225 mm wide and 1 to 40 mm high.")]
    Box { n: usize },
    #[error("Element {n}: text size must be 3 to 72 pt.")]
    TextSize { n: usize },
    #[error("Element {n}: rotation must be 0 to 359°.")]
    Rotation { n: usize },
    #[error("Element {n}: colors are 0 to 100%.")]
    Color { n: usize },
    #[error("Element {n}: the position is too far off the wristband.")]
    Position { n: usize },
    #[error("Element {n}: the panel must be 0.1 to 227 mm wide and 0.1 to 42 mm high.")]
    Panel { n: usize },
}
