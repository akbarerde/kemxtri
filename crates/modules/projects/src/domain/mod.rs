//! Pure domain model: no IO, no serialization.

mod error;
mod project;
mod wristband;

pub(crate) use error::DomainError;
pub(crate) use project::{Description, Project, ProjectId, ProjectName};
pub(crate) use wristband::{
    Category, Material, Quantity, SecurityCut, Wristband, WristbandDescription, WristbandId,
    WristbandName, WristbandSettings, WristbandStatus,
};

/// Trims `raw` and checks it holds at most `max` characters (Unicode scalar
/// values, not bytes). An empty result is rejected unless `allow_empty`.
fn bounded_text(
    raw: &str,
    field: &'static str,
    max: usize,
    allow_empty: bool,
) -> Result<String, DomainError> {
    let value = raw.trim();
    if value.is_empty() && !allow_empty {
        return Err(DomainError::Empty { field });
    }
    if value.chars().count() > max {
        return Err(DomainError::TooLong { field, max });
    }
    Ok(value.to_owned())
}
