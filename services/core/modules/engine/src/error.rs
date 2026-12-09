//! Engine failures. [`EngineError::message`] is what the UI shows; the
//! English text is for logs.

use kemxtri_kernel::message::Message;

/// Why the engine could not inspect, compose or rasterize.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum EngineError {
    #[error("the file is not a readable PDF")]
    UnreadablePdf,
    #[error("the PDF is password-protected")]
    EncryptedPdf,
    #[error("the PDF has no pages")]
    NoPages,
    #[error("the PDF has more than one page")]
    TooManyPages,
    #[error("the PDF page is rotated")]
    RotatedPdf,
    #[error("the artwork file is larger than 5 MB")]
    ArtworkTooLarge,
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

impl EngineError {
    /// What the UI shows, in its language (inside a command's message).
    pub fn message(&self) -> Message {
        match self {
            Self::UnreadablePdf => Message::new("error.engine.unreadablePdf"),
            Self::EncryptedPdf => Message::new("error.engine.encrypted"),
            Self::NoPages => Message::new("error.engine.noPages"),
            Self::TooManyPages => Message::new("error.engine.tooManyPages"),
            Self::RotatedPdf => Message::new("error.engine.rotatedPdf"),
            Self::ArtworkTooLarge => Message::new("error.engine.artworkTooLarge"),
            Self::EmptyText => Message::new("error.engine.emptyText"),
            Self::UnsupportedCharacter(c) => {
                Message::new("error.engine.character").with("char", *c)
            }
            Self::QrTooDense { .. } => Message::new("error.engine.qrTooLong"),
            Self::UnsupportedArtwork => Message::new("error.engine.unsupported"),
            Self::UnreadableImage(detail) => {
                Message::new("error.engine.image").with("detail", detail.as_str())
            }
            Self::RotatedImage => Message::new("error.engine.rotatedImage"),
            Self::ImageTooLarge => Message::new("error.engine.imageTooLarge"),
            Self::Write(detail) => {
                Message::new("error.engine.pdfWrite").with("detail", detail.as_str())
            }
            Self::Raster(detail) => {
                Message::new("error.engine.render").with("detail", detail.as_str())
            }
        }
    }
}
