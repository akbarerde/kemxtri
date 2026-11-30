/// Who wrote and when. The service builds one per command from the actor.
#[derive(Clone, Debug)]
pub struct Audit {
    pub user_id: String,
    pub at_ms: i64,
}

impl Audit {
    pub fn new(user_id: impl Into<String>, at_ms: i64) -> Self {
        Self {
            user_id: user_id.into(),
            at_ms,
        }
    }
}

/// True when `error` is a unique-constraint violation.
pub fn is_unique_violation(error: &postgres::Error) -> bool {
    error.code() == Some(&postgres::error::SqlState::UNIQUE_VIOLATION)
}

/// True when `error` is a foreign-key violation.
pub fn is_foreign_key_violation(error: &postgres::Error) -> bool {
    error.code() == Some(&postgres::error::SqlState::FOREIGN_KEY_VIOLATION)
}

/// True when `error` is a check-constraint violation.
pub fn is_check_violation(error: &postgres::Error) -> bool {
    error.code() == Some(&postgres::error::SqlState::CHECK_VIOLATION)
}

/// The version a client loaded, as the integer stored in `version`. A value
/// that is not a whole number matches no record, so such a save conflicts.
pub fn expected_version(version: Option<f64>) -> Option<i64> {
    version.map(|v| {
        if v.is_finite() && v.fract() == 0.0 && v.abs() < 9.0e15 {
            v as i64
        } else {
            -1
        }
    })
}
