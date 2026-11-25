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
    #[error("the character “{0}” cannot be printed")]
    UnsupportedCharacter(char),
    /// The QR symbol would not be Version 1 (41 means it does not fit at all).
    /// No QR version (up to 40) holds the text; `version` is 41.
    #[error("the text is too long for a QR code")]
    QrTooDense { version: i16 },
    #[error("the file is not a PDF, PNG or JPEG")]
    UnsupportedArtwork,
    #[error("the image can't be read: {0}")]
    UnreadableImage(String),
    /// The JPEG's EXIF orientation turns or mirrors it for display.
    #[error("the JPEG is stored rotated or mirrored")]
    RotatedImage,
    /// Decoded, the image would take more than 64 MB.
    #[error("the image has too many pixels")]
    ImageTooLarge,
    #[error("PDF writing failed: {0}")]
    Write(String),
    #[error("rendering failed: {0}")]
    Raster(String),
}
