//! Engine failures.

/// Why the engine could not inspect, compose or rasterize.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EngineError {
    #[error("the file is not a readable PDF")]
    UnreadablePdf,
    #[error("the PDF is password-protected")]
    EncryptedPdf,
    #[error("the PDF has no pages")]
    NoPages,
    #[error("the text is empty")]
    EmptyText,
    #[error("the text has {len} characters; at most {max} fit")]
    TextTooLong { max: usize, len: usize },
    #[error("the character “{0}” cannot be printed")]
    UnsupportedCharacter(char),
    /// The QR symbol would not be Version 1 (41 means it does not fit at all).
    #[error("the QR code needs version {version}; only version 1 fits the panel")]
    QrTooDense { version: i16 },
    #[error("a panel at x = {x_mm} mm does not fit on the wristband")]
    PanelOutOfBounds { x_mm: f64 },
    #[error("the file is not a PDF, PNG or JPEG")]
    UnsupportedArtwork,
    #[error("the image can't be read: {0}")]
    UnreadableImage(String),
    /// Decoded, the image would take more than 64 MB.
    #[error("the image has too many pixels")]
    ImageTooLarge,
    #[error("PDF writing failed: {0}")]
    Write(String),
    #[error("rendering failed: {0}")]
    Raster(String),
}
