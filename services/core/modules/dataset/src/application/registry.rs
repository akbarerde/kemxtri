//! Where the codes of every PC are registered.
//!
//! A code printed on a wristband must be unique across all of KEMXTRI, so the
//! registry lives on the server. The dataset module only knows this port:
//! the app plugs in the server (or nothing, for a PC that works alone).

/// Why the registry could not be used.
#[derive(Debug)]
pub enum RegistryError {
    /// The server can't be reached: no new codes can be made.
    Unavailable,
    /// One or more numbers in a requested sequence were already issued.
    RangeTaken,
    /// Anything else, in English.
    Failed(String),
}

/// The registry of issued codes, shared by all PCs.
pub trait CodeRegistry {
    /// Claims a sequential number range as a unit before using it.
    fn reserve_range(
        &self,
        wristband_id: &str,
        project_id: &str,
        codes: &[String],
    ) -> Result<(), RegistryError>;

    /// Registers `codes` for the wristband (`source` is `generated`,
    /// `imported` or `manual`) and returns the ones another wristband already
    /// has. None of those is registered: the caller draws others.
    fn register(
        &self,
        wristband_id: &str,
        project_id: &str,
        source: &str,
        codes: &[String],
    ) -> Result<Vec<String>, RegistryError>;

    /// The wristband's `codes` are retired (all its active codes when `None`).
    fn retire(&self, wristband_id: &str, codes: Option<&[String]>) -> Result<(), RegistryError>;
}

/// A PC with no registry but its own: nothing is taken, nothing is told.
pub struct LocalOnly;

impl CodeRegistry for LocalOnly {
    fn reserve_range(&self, _: &str, _: &str, _: &[String]) -> Result<(), RegistryError> {
        Ok(())
    }

    fn register(
        &self,
        _: &str,
        _: &str,
        _: &str,
        _: &[String],
    ) -> Result<Vec<String>, RegistryError> {
        Ok(Vec::new())
    }

    fn retire(&self, _: &str, _: Option<&[String]>) -> Result<(), RegistryError> {
        Ok(())
    }
}
