//! What the use cases need from storage.

use crate::domain::{RunRange, Scope};

/// A stored run.
pub(crate) struct RunRecord {
    pub(crate) id: String,
    pub(crate) wristband_id: String,
    pub(crate) project_id: String,
    pub(crate) scope: Scope,
    pub(crate) range: RunRange,
    pub(crate) generated_at_ms: i64,
}

/// Run storage.
pub(crate) trait RunRepository {
    fn insert(&self, run: &RunRecord) -> Result<(), String>;
    /// The wristband's newest run.
    fn latest(&self, wristband_id: &str) -> Result<Option<RunRecord>, String>;
    /// Every run of the wristband, oldest first.
    fn all(&self, wristband_id: &str) -> Result<Vec<RunRecord>, String>;
    /// Every run on this PC, newest first.
    fn every(&self) -> Result<Vec<RunRecord>, String>;
    /// Runs generated at or after `since_ms`, oldest first.
    fn since(&self, since_ms: i64) -> Result<Vec<RunRecord>, String>;
    fn delete_by_wristband(&self, wristband_id: &str) -> Result<(), String>;
    fn delete_by_project(&self, project_id: &str) -> Result<(), String>;
}
