//! The project aggregate: a named job that groups wristbands.

use kemxtri_kernel::define_id;

use super::{DomainError, bounded_text};

define_id!(ProjectId);

/// A trimmed project name of 1 to [`ProjectName::MAX`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectName(String);

impl ProjectName {
    pub(crate) const MAX: usize = 120;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "name", Self::MAX, false).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A trimmed, optional project description of at most
/// [`Description::MAX`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Description(String);

impl Description {
    pub(crate) const MAX: usize = 2000;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "description", Self::MAX, true).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A project as stored. Timestamps are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Project {
    pub(crate) id: ProjectId,
    pub(crate) name: ProjectName,
    pub(crate) description: Description,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
}

impl Project {
    /// A new project with a fresh id, created and updated at `now_ms`.
    pub(crate) fn new(name: ProjectName, description: Description, now_ms: i64) -> Self {
        Self {
            id: ProjectId::new(),
            name,
            description,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        }
    }

    /// Replaces the editable fields and marks the project updated.
    pub(crate) fn edit(&mut self, name: ProjectName, description: Description, now_ms: i64) {
        self.name = name;
        self.description = description;
        self.updated_at_ms = now_ms;
    }
}
