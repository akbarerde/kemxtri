//! Why an artwork file is not accepted.

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum DomainError {
    #[error("the file is larger than {max} bytes")]
    TooLarge { max: u64 },
    #[error("the PDF has {count} pages")]
    PageCount { count: usize },
    #[error("the page is rotated")]
    Rotated,
    #[error("the trim box is {width_mm} × {height_mm} mm")]
    TrimSize { width_mm: f64, height_mm: f64 },
    #[error("the file name is empty or too long")]
    FileName,
}
