//! The public use cases of the projects module.

use std::collections::HashSet;
use std::str::FromStr;

use kemxtri_kernel::clock::Clock;
use rusqlite::Connection;

use super::dto::{
    ProjectDto, ProjectInput, ProjectsOverview, SecurityCutDto, WristbandDto, WristbandInput,
    WristbandStatusDto,
};
use super::error::ProjectsError;
use super::ports::{ProjectRepository, ProjectRow, RepoError, WristbandRow};
use crate::domain::{
    Category, Description, Material, Project, ProjectId, ProjectName, Quantity, SecurityCut,
    Wristband, WristbandDescription, WristbandId, WristbandName, WristbandSettings,
    WristbandStatus,
};
use crate::infrastructure::sqlite::SqliteProjectRepository;

/// Projects and wristbands use cases over one SQLite connection.
pub struct Projects<'a> {
    repo: SqliteProjectRepository<'a>,
    clock: &'a dyn Clock,
}

impl<'a> Projects<'a> {
    /// The facade over `conn`, whose schema must include [`crate::migrations`].
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqliteProjectRepository::new(conn),
            clock,
        }
    }

    pub fn create_project(&self, input: ProjectInput) -> Result<ProjectDto, ProjectsError> {
        let project = Project::new(
            ProjectName::parse(&input.name)?,
            Description::parse(&input.description)?,
            self.clock.now_unix_ms(),
        );
        self.repo.insert_project(&project)?;
        self.project_dto(project.id)
    }

    pub fn update_project(
        &self,
        id: &str,
        input: ProjectInput,
    ) -> Result<ProjectDto, ProjectsError> {
        let id = project_id(id)?;
        let name = ProjectName::parse(&input.name)?;
        let description = Description::parse(&input.description)?;
        self.repo.atomically(|| {
            let mut project = self
                .repo
                .find_project(id)?
                .ok_or_else(|| missing_project(id))?;
            project.edit(name, description, self.clock.now_unix_ms());
            self.repo.update_project(&project)?;
            Ok::<_, ProjectsError>(())
        })?;
        self.project_dto(id)
    }

    /// Deletes the project together with its wristbands.
    pub fn delete_project(&self, id: &str) -> Result<(), ProjectsError> {
        let id = project_id(id)?;
        if self.repo.delete_project(id)? {
            Ok(())
        } else {
            Err(missing_project(id))
        }
    }

    pub fn get_project(&self, id: &str) -> Result<ProjectDto, ProjectsError> {
        self.project_dto(project_id(id)?)
    }

    /// Every project, most recently updated first (ties by name).
    pub fn list_projects(&self) -> Result<Vec<ProjectDto>, ProjectsError> {
        Ok(self
            .repo
            .project_rows(None)?
            .into_iter()
            .map(to_project_dto)
            .collect())
    }

    /// The `limit` most recently updated projects.
    pub fn recent_projects(&self, limit: u32) -> Result<Vec<ProjectDto>, ProjectsError> {
        Ok(self
            .repo
            .project_rows(Some(limit))?
            .into_iter()
            .map(to_project_dto)
            .collect())
    }

    pub fn add_wristband(
        &self,
        project_id_raw: &str,
        input: WristbandInput,
    ) -> Result<WristbandDto, ProjectsError> {
        let project = project_id(project_id_raw)?;
        let wristband = self.repo.atomically(|| {
            if self.repo.find_project(project)?.is_none() {
                return Err(missing_project(project));
            }
            let settings = settings(input)?;
            self.ensure_name_free(project, &settings.name, None)?;
            let now = self.clock.now_unix_ms();
            let wristband = Wristband::new(project, settings, now);
            self.repo
                .insert_wristband(&wristband)
                .map_err(|e| duplicate_or(e, &wristband.settings.name))?;
            self.repo.touch_project(project, now)?;
            Ok(wristband.id)
        })?;
        self.wristband_dto(wristband)
    }

    pub fn update_wristband(
        &self,
        id: &str,
        input: WristbandInput,
    ) -> Result<WristbandDto, ProjectsError> {
        let id = wristband_id(id)?;
        self.repo.atomically(|| {
            let mut wristband = self
                .repo
                .find_wristband(id)?
                .ok_or_else(|| missing_wristband(id))?;
            let settings = settings(input)?;
            self.ensure_name_free(wristband.project_id, &settings.name, Some(id))?;
            let now = self.clock.now_unix_ms();
            wristband.edit(settings, now);
            self.repo
                .update_wristband(&wristband)
                .map_err(|e| duplicate_or(e, &wristband.settings.name))?;
            self.repo.touch_project(wristband.project_id, now)?;
            Ok::<_, ProjectsError>(())
        })?;
        self.wristband_dto(id)
    }

    pub fn delete_wristband(&self, id: &str) -> Result<(), ProjectsError> {
        let id = wristband_id(id)?;
        self.repo.atomically(|| {
            let wristband = self
                .repo
                .find_wristband(id)?
                .ok_or_else(|| missing_wristband(id))?;
            self.repo.delete_wristband(id)?;
            self.repo
                .touch_project(wristband.project_id, self.clock.now_unix_ms())?;
            Ok(())
        })
    }

    /// Sets where the wristband is in the production flow (the composition
    /// root derives it from artwork, data, layout and lock). No-op when
    /// unchanged.
    pub fn set_status(&self, id: &str, status: WristbandStatusDto) -> Result<(), ProjectsError> {
        let id = wristband_id(id)?;
        let status = match status {
            WristbandStatusDto::InProgress => WristbandStatus::InProgress,
            WristbandStatusDto::ReadyToExport => WristbandStatus::ReadyToExport,
            WristbandStatusDto::Exported => WristbandStatus::Exported,
        };
        self.repo.atomically(|| {
            let mut wristband = self
                .repo
                .find_wristband(id)?
                .ok_or_else(|| missing_wristband(id))?;
            if wristband.status == status {
                return Ok(());
            }
            let now = self.clock.now_unix_ms();
            wristband.status = status;
            wristband.updated_at_ms = now;
            self.repo.update_wristband(&wristband)?;
            self.repo.touch_project(wristband.project_id, now)?;
            Ok::<_, ProjectsError>(())
        })
    }

    pub fn get_wristband(&self, id: &str) -> Result<WristbandDto, ProjectsError> {
        self.wristband_dto(wristband_id(id)?)
    }

    /// Wristbands of one project, or of all projects when `None`; most
    /// recently updated first.
    pub fn list_wristbands(
        &self,
        project_id_raw: Option<&str>,
    ) -> Result<Vec<WristbandDto>, ProjectsError> {
        let project = project_id_raw.map(project_id).transpose()?;
        Ok(self
            .repo
            .wristband_rows(project)?
            .into_iter()
            .map(to_wristband_dto)
            .collect())
    }

    /// Distinct categories ignoring case, each in its most recently used
    /// casing, sorted A→Z.
    pub fn list_categories(&self) -> Result<Vec<String>, ProjectsError> {
        Ok(distinct_sorted(self.repo.categories_by_recency()?))
    }

    /// Distinct materials ignoring case, like [`Projects::list_categories`].
    pub fn list_materials(&self) -> Result<Vec<String>, ProjectsError> {
        Ok(distinct_sorted(self.repo.materials_by_recency()?))
    }

    pub fn overview(&self) -> Result<ProjectsOverview, ProjectsError> {
        let (active_projects, wristbands_in_progress) = self.repo.overview_counts()?;
        Ok(ProjectsOverview {
            active_projects,
            wristbands_in_progress,
        })
    }

    fn ensure_name_free(
        &self,
        project: ProjectId,
        name: &WristbandName,
        except: Option<WristbandId>,
    ) -> Result<(), ProjectsError> {
        if self
            .repo
            .wristband_name_taken(project, &name.key(), except)?
        {
            return Err(ProjectsError::DuplicateWristbandName {
                name: name.as_str().to_owned(),
            });
        }
        Ok(())
    }

    fn project_dto(&self, id: ProjectId) -> Result<ProjectDto, ProjectsError> {
        self.repo
            .project_row(id)?
            .map(to_project_dto)
            .ok_or_else(|| missing_project(id))
    }

    fn wristband_dto(&self, id: WristbandId) -> Result<WristbandDto, ProjectsError> {
        self.repo
            .wristband_row(id)?
            .map(to_wristband_dto)
            .ok_or_else(|| missing_wristband(id))
    }
}

impl From<RepoError> for ProjectsError {
    fn from(error: RepoError) -> Self {
        match error {
            RepoError::DuplicateWristbandName => Self::DuplicateWristbandName {
                name: String::new(),
            },
            RepoError::Storage(message) => Self::Storage(message),
        }
    }
}

/// Maps a uniqueness violation to the error naming `name`.
fn duplicate_or(error: RepoError, name: &WristbandName) -> ProjectsError {
    match error {
        RepoError::DuplicateWristbandName => ProjectsError::DuplicateWristbandName {
            name: name.as_str().to_owned(),
        },
        other => other.into(),
    }
}

/// Keeps the first (most recent) casing of each value, then sorts A→Z.
fn distinct_sorted(by_recency: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut values: Vec<String> = by_recency
        .into_iter()
        .filter(|v| seen.insert(v.to_lowercase()))
        .collect();
    values.sort_by_cached_key(|v| (v.to_lowercase(), v.clone()));
    values
}

fn settings(input: WristbandInput) -> Result<WristbandSettings, ProjectsError> {
    Ok(WristbandSettings {
        name: WristbandName::parse(&input.name)?,
        description: WristbandDescription::parse(&input.description)?,
        category: Category::parse(&input.category)?,
        material: Material::parse(&input.material)?,
        quantity: Quantity::new(input.quantity)?,
        security_cut: match input.security_cut {
            SecurityCutDto::Left => SecurityCut::Left,
            SecurityCutDto::Right => SecurityCut::Right,
        },
    })
}

fn project_id(raw: &str) -> Result<ProjectId, ProjectsError> {
    ProjectId::from_str(raw).map_err(|_| ProjectsError::NotFound {
        entity: "project",
        id: raw.to_owned(),
    })
}

fn wristband_id(raw: &str) -> Result<WristbandId, ProjectsError> {
    WristbandId::from_str(raw).map_err(|_| ProjectsError::NotFound {
        entity: "wristband",
        id: raw.to_owned(),
    })
}

fn missing_project(id: ProjectId) -> ProjectsError {
    ProjectsError::NotFound {
        entity: "project",
        id: id.to_string(),
    }
}

fn missing_wristband(id: WristbandId) -> ProjectsError {
    ProjectsError::NotFound {
        entity: "wristband",
        id: id.to_string(),
    }
}

fn to_project_dto(row: ProjectRow) -> ProjectDto {
    let ProjectRow {
        project,
        wristband_count,
    } = row;
    ProjectDto {
        id: project.id.to_string(),
        name: project.name.as_str().to_owned(),
        description: project.description.as_str().to_owned(),
        wristband_count,
        created_at_ms: project.created_at_ms as f64,
        updated_at_ms: project.updated_at_ms as f64,
    }
}

fn to_wristband_dto(row: WristbandRow) -> WristbandDto {
    let WristbandRow {
        wristband: w,
        project_name,
    } = row;
    WristbandDto {
        id: w.id.to_string(),
        project_id: w.project_id.to_string(),
        project_name,
        name: w.settings.name.as_str().to_owned(),
        description: w.settings.description.as_str().to_owned(),
        category: w.settings.category.as_str().to_owned(),
        material: w.settings.material.as_str().to_owned(),
        quantity: w.settings.quantity.get(),
        security_cut: match w.settings.security_cut {
            SecurityCut::Left => SecurityCutDto::Left,
            SecurityCut::Right => SecurityCutDto::Right,
        },
        status: match w.status {
            WristbandStatus::InProgress => WristbandStatusDto::InProgress,
            WristbandStatus::ReadyToExport => WristbandStatusDto::ReadyToExport,
            WristbandStatus::Exported => WristbandStatusDto::Exported,
        },
        created_at_ms: w.created_at_ms as f64,
        updated_at_ms: w.updated_at_ms as f64,
    }
}
