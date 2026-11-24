//! The storage port the facade depends on.

use crate::domain::{Project, ProjectId, Wristband, WristbandId};

/// A project with its wristband count.
pub(crate) struct ProjectRow {
    pub(crate) project: Project,
    pub(crate) wristband_count: u32,
}

/// A wristband with the name of its project.
pub(crate) struct WristbandRow {
    pub(crate) wristband: Wristband,
    pub(crate) project_name: String,
}

/// Storage failures seen by the facade.
#[derive(Debug)]
pub(crate) enum RepoError {
    /// The `(project_id, name_key)` uniqueness rule was violated.
    DuplicateWristbandName,
    /// Anything else, including rows that no longer pass domain rules.
    Storage(String),
}

/// Persistence for projects and wristbands.
pub(crate) trait ProjectRepository {
    /// Runs `f` in one transaction: commits when it returns `Ok`, rolls back
    /// otherwise.
    fn atomically<T, E: From<RepoError>>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<T, E>;

    fn insert_project(&self, project: &Project) -> Result<(), RepoError>;
    fn update_project(&self, project: &Project) -> Result<(), RepoError>;
    /// Deletes the project and its wristbands; `false` when it did not exist.
    fn delete_project(&self, id: ProjectId) -> Result<bool, RepoError>;
    fn find_project(&self, id: ProjectId) -> Result<Option<Project>, RepoError>;
    fn project_row(&self, id: ProjectId) -> Result<Option<ProjectRow>, RepoError>;
    /// Newest `updated_at_ms` first, ties by name; at most `limit` rows.
    fn project_rows(&self, limit: Option<u32>) -> Result<Vec<ProjectRow>, RepoError>;
    /// Sets the project's `updated_at_ms`.
    fn touch_project(&self, id: ProjectId, now_ms: i64) -> Result<(), RepoError>;

    fn insert_wristband(&self, wristband: &Wristband) -> Result<(), RepoError>;
    fn update_wristband(&self, wristband: &Wristband) -> Result<(), RepoError>;
    fn delete_wristband(&self, id: WristbandId) -> Result<(), RepoError>;
    fn find_wristband(&self, id: WristbandId) -> Result<Option<Wristband>, RepoError>;
    fn wristband_row(&self, id: WristbandId) -> Result<Option<WristbandRow>, RepoError>;
    /// Newest `updated_at_ms` first, optionally only one project's.
    fn wristband_rows(&self, project: Option<ProjectId>) -> Result<Vec<WristbandRow>, RepoError>;
    /// Whether another wristband (not `except`) in the project has `name_key`.
    fn wristband_name_taken(
        &self,
        project: ProjectId,
        name_key: &str,
        except: Option<WristbandId>,
    ) -> Result<bool, RepoError>;

    /// Every wristband category, most recently updated first (may repeat).
    fn categories_by_recency(&self) -> Result<Vec<String>, RepoError>;

    /// Every non-empty material, most recently updated wristband first.
    fn materials_by_recency(&self) -> Result<Vec<String>, RepoError>;
    /// `(active projects, wristbands in progress)`.
    fn overview_counts(&self) -> Result<(u32, u32), RepoError>;
}
