//! Rule violations; the application layer words them for the UI.

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum DomainError {
    #[error("the file is larger than 5 MB")]
    TooLarge,
    #[error("the PDF has {count} pages")]
    PageCount { count: usize },
    #[error("the page is rotated")]
    Rotated,
    #[error("the page or image has no size")]
    EmptyPage,
    #[error("the artwork is not 225 × 20 mm and no fit was chosen")]
    NeedsFit,
    #[error("the file name is empty or too long")]
    FileName,
}
