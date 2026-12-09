//! [`ProjectRepository`] over a borrowed SQLite connection.

use std::str::FromStr;

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::application::ports::{ProjectRepository, ProjectRow, RepoError, WristbandRow};
use crate::domain::{
    Category, Description, DomainError, Material, Project, ProjectId, ProjectName, Quantity,
    SecurityCut, Wristband, WristbandDescription, WristbandId, WristbandName, WristbandSettings,
    WristbandStatus,
};

/// Stores projects in `projects_projects` and wristbands in
/// `projects_wristbands`.
pub(crate) struct SqliteProjectRepository<'a>(&'a Connection);

impl<'a> SqliteProjectRepository<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }
}

const PROJECT_SELECT: &str = "SELECT p.id, p.name, p.description, p.created_at_ms, p.updated_at_ms,
        (SELECT COUNT(*) FROM projects_wristbands w WHERE w.project_id = p.id)
    FROM projects_projects p";

const WRISTBAND_SELECT: &str = "SELECT w.id, w.project_id, w.name, w.category, w.quantity,
        w.security_cut, w.description, w.material, w.status, w.created_at_ms,
        w.updated_at_ms, p.name
    FROM projects_wristbands w JOIN projects_projects p ON p.id = w.project_id";

impl From<rusqlite::Error> for RepoError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error() {
            Some(e)
                if e.code == ErrorCode::ConstraintViolation
                    && e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
            {
                Self::DuplicateWristbandName
            }
            _ => Self::Storage(error.to_string()),
        }
    }
}

impl From<DomainError> for RepoError {
    fn from(error: DomainError) -> Self {
        Self::Storage(format!("stored row breaks a domain rule: {error}"))
    }
}

impl ProjectRepository for SqliteProjectRepository<'_> {
    fn atomically<T, E: From<RepoError>>(&self, f: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        // A savepoint, so it also works inside the caller's transaction
        // (the composition root runs multi-module workflows in one).
        self.0
            .execute_batch("SAVEPOINT projects_op")
            .map_err(|e| E::from(e.into()))?;
        match f() {
            Ok(out) => {
                self.0
                    .execute_batch("RELEASE projects_op")
                    .map_err(|e| E::from(e.into()))?;
                Ok(out)
            }
            Err(error) => {
                let _ = self
                    .0
                    .execute_batch("ROLLBACK TO projects_op; RELEASE projects_op");
                Err(error)
            }
        }
    }

    fn insert_project(&self, p: &Project) -> Result<(), RepoError> {
        self.0.execute(
            "INSERT INTO projects_projects (id, name, description, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                p.id.to_string(),
                p.name.as_str(),
                p.description.as_str(),
                p.created_at_ms,
                p.updated_at_ms
            ],
        )?;
        Ok(())
    }

    fn update_project(&self, p: &Project) -> Result<(), RepoError> {
        self.0.execute(
            "UPDATE projects_projects SET name = ?2, description = ?3, updated_at_ms = ?4
             WHERE id = ?1",
            params![
                p.id.to_string(),
                p.name.as_str(),
                p.description.as_str(),
                p.updated_at_ms
            ],
        )?;
        Ok(())
    }

    fn delete_project(&self, id: ProjectId) -> Result<bool, RepoError> {
        // Explicit child delete, so the result does not depend on the
        // connection's `foreign_keys` pragma.
        self.atomically(|| {
            let id = id.to_string();
            self.0.execute(
                "DELETE FROM projects_wristbands WHERE project_id = ?1",
                [&id],
            )?;
            let deleted = self
                .0
                .execute("DELETE FROM projects_projects WHERE id = ?1", [&id])?;
            Ok(deleted > 0)
        })
    }

    fn find_project(&self, id: ProjectId) -> Result<Option<Project>, RepoError> {
        Ok(self.project_row(id)?.map(|row| row.project))
    }

    fn project_row(&self, id: ProjectId) -> Result<Option<ProjectRow>, RepoError> {
        self.0
            .query_row(
                &format!("{PROJECT_SELECT} WHERE p.id = ?1"),
                [id.to_string()],
                RawProject::read,
            )
            .optional()?
            .map(RawProject::into_row)
            .transpose()
    }

    fn project_rows(&self) -> Result<Vec<ProjectRow>, RepoError> {
        let mut stmt = self.0.prepare(&format!(
            "{PROJECT_SELECT} ORDER BY p.updated_at_ms DESC, p.name COLLATE NOCASE, p.id"
        ))?;
        let raw = stmt
            .query_map([], RawProject::read)?
            .collect::<Result<Vec<_>, _>>()?;
        raw.into_iter().map(RawProject::into_row).collect()
    }

    fn touch_project(&self, id: ProjectId, now_ms: i64) -> Result<(), RepoError> {
        self.0.execute(
            "UPDATE projects_projects SET updated_at_ms = ?2 WHERE id = ?1",
            params![id.to_string(), now_ms],
        )?;
        Ok(())
    }

    fn insert_wristband(&self, w: &Wristband) -> Result<(), RepoError> {
        let s = &w.settings;
        self.0.execute(
            "INSERT INTO projects_wristbands (id, project_id, name, name_key, category, quantity,
                security_cut, description, material, status, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                w.id.to_string(),
                w.project_id.to_string(),
                s.name.as_str(),
                s.name.key(),
                s.category.as_str(),
                s.quantity.get(),
                s.security_cut.as_str(),
                s.description.as_str(),
                s.material.as_str(),
                w.status.as_str(),
                w.created_at_ms,
                w.updated_at_ms
            ],
        )?;
        Ok(())
    }

    fn update_wristband(&self, w: &Wristband) -> Result<(), RepoError> {
        let s = &w.settings;
        self.0.execute(
            "UPDATE projects_wristbands SET name = ?2, name_key = ?3, category = ?4,
                quantity = ?5, security_cut = ?6, description = ?7, material = ?8,
                status = ?9, updated_at_ms = ?10
             WHERE id = ?1",
            params![
                w.id.to_string(),
                s.name.as_str(),
                s.name.key(),
                s.category.as_str(),
                s.quantity.get(),
                s.security_cut.as_str(),
                s.description.as_str(),
                s.material.as_str(),
                w.status.as_str(),
                w.updated_at_ms
            ],
        )?;
        Ok(())
    }

    fn delete_wristband(&self, id: WristbandId) -> Result<(), RepoError> {
        self.0.execute(
            "DELETE FROM projects_wristbands WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    }

    fn find_wristband(&self, id: WristbandId) -> Result<Option<Wristband>, RepoError> {
        Ok(self.wristband_row(id)?.map(|row| row.wristband))
    }

    fn wristband_row(&self, id: WristbandId) -> Result<Option<WristbandRow>, RepoError> {
        self.0
            .query_row(
                &format!("{WRISTBAND_SELECT} WHERE w.id = ?1"),
                [id.to_string()],
                RawWristband::read,
            )
            .optional()?
            .map(RawWristband::into_row)
            .transpose()
    }

    fn wristband_rows(&self, project: Option<ProjectId>) -> Result<Vec<WristbandRow>, RepoError> {
        let mut stmt = self.0.prepare(&format!(
            "{WRISTBAND_SELECT} WHERE ?1 IS NULL OR w.project_id = ?1
             ORDER BY w.updated_at_ms DESC, w.name COLLATE NOCASE, w.id"
        ))?;
        let raw = stmt
            .query_map([project.map(|p| p.to_string())], RawWristband::read)?
            .collect::<Result<Vec<_>, _>>()?;
        raw.into_iter().map(RawWristband::into_row).collect()
    }

    fn wristband_name_taken(
        &self,
        project: ProjectId,
        name_key: &str,
        except: Option<WristbandId>,
    ) -> Result<bool, RepoError> {
        // Derive the key from each stored name on load: a landed row whose
        // stored name_key disagrees with its name must not bypass (or falsely
        // trigger) the per-project uniqueness rule.
        let mut stmt = self.0.prepare(
            "SELECT name FROM projects_wristbands
             WHERE project_id = ?1 AND (?2 IS NULL OR id <> ?2)",
        )?;
        let names = stmt
            .query_map(
                params![project.to_string(), except.map(|e| e.to_string())],
                |r| r.get::<_, String>(0),
            )?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(names.iter().any(|name| {
            let derived = WristbandName::parse(name)
                .map(|parsed| parsed.key())
                .unwrap_or_else(|_| name.trim().to_lowercase());
            derived == name_key
        }))
    }

    fn categories_by_recency(&self) -> Result<Vec<String>, RepoError> {
        // Only domain-valid categories are offered as suggestions; landed
        // out-of-range values (import/restore copy rows verbatim) are dropped.
        let mut stmt = self.0.prepare(
            "SELECT category FROM projects_wristbands ORDER BY updated_at_ms DESC, rowid DESC LIMIT 10000",
        )?;
        let categories = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        Ok(categories
            .iter()
            .filter_map(|raw| Category::parse(raw).ok().map(|c| c.as_str().to_owned()))
            .collect())
    }

    fn overview_counts(&self) -> Result<(u32, u32), RepoError> {
        Ok(self.0.query_row(
            "SELECT
                (SELECT COUNT(*) FROM projects_projects p
                 WHERE EXISTS (SELECT 1 FROM projects_wristbands w
                               WHERE w.project_id = p.id AND w.status <> 'exported')),
                (SELECT COUNT(*) FROM projects_wristbands WHERE status = 'in_progress')",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }
}

/// A `projects_projects` row before domain validation.
struct RawProject {
    id: String,
    name: String,
    description: String,
    created_at_ms: i64,
    updated_at_ms: i64,
    wristband_count: u32,
}

impl RawProject {
    fn read(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            name: r.get(1)?,
            description: r.get(2)?,
            created_at_ms: r.get(3)?,
            updated_at_ms: r.get(4)?,
            wristband_count: r.get(5)?,
        })
    }

    fn into_row(self) -> Result<ProjectRow, RepoError> {
        Ok(ProjectRow {
            project: Project {
                id: parse_id(&self.id)?,
                name: ProjectName::parse(&self.name)?,
                description: Description::parse(&self.description)?,
                created_at_ms: self.created_at_ms,
                updated_at_ms: self.updated_at_ms,
            },
            wristband_count: self.wristband_count,
        })
    }
}

/// A `projects_wristbands` row (plus project name) before domain validation.
struct RawWristband {
    id: String,
    project_id: String,
    name: String,
    category: String,
    quantity: u32,
    security_cut: String,
    description: String,
    material: String,
    status: String,
    created_at_ms: i64,
    updated_at_ms: i64,
    project_name: String,
}

impl RawWristband {
    fn read(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            project_id: r.get(1)?,
            name: r.get(2)?,
            category: r.get(3)?,
            quantity: r.get(4)?,
            security_cut: r.get(5)?,
            description: r.get(6)?,
            material: r.get(7)?,
            status: r.get(8)?,
            created_at_ms: r.get(9)?,
            updated_at_ms: r.get(10)?,
            project_name: r.get(11)?,
        })
    }

    fn into_row(self) -> Result<WristbandRow, RepoError> {
        Ok(WristbandRow {
            wristband: Wristband {
                id: parse_id(&self.id)?,
                project_id: parse_id(&self.project_id)?,
                settings: WristbandSettings {
                    name: WristbandName::parse(&self.name)?,
                    description: WristbandDescription::parse(&self.description)?,
                    category: Category::parse(&self.category)?,
                    material: Material::stored(&self.material)?,
                    quantity: Quantity::new(self.quantity)?,
                    security_cut: SecurityCut::parse(&self.security_cut)?,
                },
                status: WristbandStatus::parse(&self.status)?,
                created_at_ms: self.created_at_ms,
                updated_at_ms: self.updated_at_ms,
            },
            project_name: ProjectName::parse(&self.project_name)?.as_str().to_owned(),
        })
    }
}

fn parse_id<T: FromStr>(raw: &str) -> Result<T, RepoError> {
    T::from_str(raw).map_err(|_| RepoError::Storage(format!("stored id is not a UUID: {raw}")))
}
