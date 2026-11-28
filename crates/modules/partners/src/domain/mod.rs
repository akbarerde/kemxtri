//! Partner identifiers and input rules.

use kemxtri_kernel::define_id;

define_id!(PartnerId);

pub(crate) const CODE_MAX: usize = 20;
pub(crate) const PAYMENT_TERMS_MAX: u32 = 365;

pub(crate) enum DomainError {
    Empty { field: &'static str },
    TooLong { field: &'static str, max: usize },
    InvalidEmail,
    InvalidPaymentTerms,
}

pub(crate) fn bounded_text(
    raw: &str,
    field: &'static str,
    max: usize,
) -> Result<String, DomainError> {
    let value = optional_text(raw, field, max)?;
    if value.is_empty() {
        return Err(DomainError::Empty { field });
    }
    Ok(value)
}

pub(crate) fn optional_text(
    raw: &str,
    field: &'static str,
    max: usize,
) -> Result<String, DomainError> {
    let value = raw.trim();
    if value.chars().count() > max {
        return Err(DomainError::TooLong { field, max });
    }
    Ok(value.to_owned())
}

pub(crate) fn email(raw: &str) -> Result<String, DomainError> {
    let value = optional_text(raw, "email", 80)?;
    if value.is_empty()
        || value.split_once('@').is_some_and(|(local, host)| {
            !local.is_empty() && !host.is_empty() && !host.contains('@')
        })
    {
        return Ok(value);
    }
    Err(DomainError::InvalidEmail)
}

pub(crate) fn payment_terms(days: u32) -> Result<u32, DomainError> {
    if days > PAYMENT_TERMS_MAX {
        return Err(DomainError::InvalidPaymentTerms);
    }
    Ok(days)
}
