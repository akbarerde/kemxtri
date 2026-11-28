//! Why a layout is refused. `n` is the element's number, from 1.
//! [`DomainError::message`] is what the UI shows; the English text is for
//! logs. Both take their numbers from [`LIMITS`].

use kemxtri_kernel::message::Message;

use super::element::{LIMITS, MAX_ELEMENTS};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DomainError {
    #[error("A layout can have at most {MAX_ELEMENTS} elements.")]
    TooMany,
    #[error("Element {n}: the id is missing or repeated.")]
    Id { n: usize },
    #[error("Element {n}: the group id is invalid.")]
    Group { n: usize },
    #[error("Element {n}: choose a source column.")]
    Column { n: usize },
    #[error("Element {n}: QR codes must be {} to {} mm.", LIMITS.qr.0, LIMITS.qr.1)]
    QrSize { n: usize },
    #[error(
        "Element {n}: the box must be {} to {} mm wide and {} to {} mm high.",
        LIMITS.width.0, LIMITS.width.1, LIMITS.height.0, LIMITS.height.1
    )]
    Box { n: usize },
    #[error("Element {n}: text size must be {} to {} pt.", LIMITS.size_pt.0, LIMITS.size_pt.1)]
    TextSize { n: usize },
    #[error("Element {n}: rotation must be 0 to 359°.")]
    Rotation { n: usize },
    #[error("Element {n}: colors are 0 to 100%.")]
    Color { n: usize },
    #[error("Element {n}: the position is too far off the wristband.")]
    Position { n: usize },
    #[error(
        "Element {n}: the panel must be {} to {} mm wide and {} to {} mm high.",
        LIMITS.panel_width.0, LIMITS.panel_width.1, LIMITS.panel_height.0, LIMITS.panel_height.1
    )]
    Panel { n: usize },
}

impl DomainError {
    /// What the UI shows, in its language.
    pub(crate) fn message(&self) -> Message {
        let at = |key: &'static str, n: usize| Message::new(key).with("n", n);
        let range = |m: Message, (min, max): (f64, f64)| m.with("min", min).with("max", max);
        let area = |m: Message, w: (f64, f64), h: (f64, f64)| {
            m.with("minWidth", w.0)
                .with("maxWidth", w.1)
                .with("minHeight", h.0)
                .with("maxHeight", h.1)
        };
        match *self {
            Self::TooMany => Message::new("error.canvas.maxElements").with("max", MAX_ELEMENTS),
            Self::Id { n } => at("error.canvas.id", n),
            Self::Group { n } => at("error.canvas.group", n),
            Self::Column { n } => at("error.canvas.source", n),
            Self::QrSize { n } => range(at("error.canvas.qrSize", n), LIMITS.qr),
            Self::Box { n } => area(at("error.canvas.box", n), LIMITS.width, LIMITS.height),
            Self::TextSize { n } => range(at("error.canvas.textSize", n), LIMITS.size_pt),
            Self::Rotation { n } => at("error.canvas.rotation", n),
            Self::Color { n } => at("error.canvas.colors", n),
            Self::Position { n } => at("error.canvas.position", n),
            Self::Panel { n } => area(
                at("error.canvas.panel", n),
                LIMITS.panel_width,
                LIMITS.panel_height,
            ),
        }
    }
}
