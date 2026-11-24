//! The wristband entity: one design ordered within a project.

use kemxtri_kernel::define_id;

use super::{DomainError, ProjectId, bounded_text};

define_id!(WristbandId);

/// A trimmed wristband name of 1 to [`WristbandName::MAX`] characters,
/// unique within its project by [`WristbandName::key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WristbandName(String);

impl WristbandName {
    pub(crate) const MAX: usize = 120;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "name", Self::MAX, false).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The case-insensitive uniqueness key: trimmed and lowercased.
    pub(crate) fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

/// A trimmed, free-text category (for example "VVIP") of 1 to
/// [`Category::MAX`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Category(String);

impl Category {
    pub(crate) const MAX: usize = 40;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "category", Self::MAX, false).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A trimmed, optional wristband description of at most
/// [`WristbandDescription::MAX`] characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WristbandDescription(String);

impl WristbandDescription {
    pub(crate) const MAX: usize = 500;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "description", Self::MAX, true).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// A trimmed, free-text material (for example "Tyvek") of 1 to
/// [`Material::MAX`] characters. Wristbands stored before materials existed
/// hold an empty one, read through [`Material::stored`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Material(String);

impl Material {
    pub(crate) const MAX: usize = 40;

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "material", Self::MAX, false).map(Self)
    }

    pub(crate) fn stored(raw: &str) -> Result<Self, DomainError> {
        bounded_text(raw, "material", Self::MAX, true).map(Self)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// How many wristbands to print: [`Quantity::MIN`] to [`Quantity::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Quantity(u32);

impl Quantity {
    pub(crate) const MIN: u32 = 1;
    pub(crate) const MAX: u32 = 100_000;

    pub(crate) fn new(value: u32) -> Result<Self, DomainError> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(DomainError::OutOfRange {
                field: "quantity",
                min: Self::MIN,
                max: Self::MAX,
            })
        }
    }

    pub(crate) fn get(self) -> u32 {
        self.0
    }
}

/// Which end of the artwork carries the security-cut closure tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SecurityCut {
    Left,
    Right,
}

impl SecurityCut {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            other => Err(DomainError::UnknownValue {
                field: "security_cut",
                value: other.to_owned(),
            }),
        }
    }
}

/// Where a wristband is in the production flow. M1 only produces
/// `InProgress`; later milestones set the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WristbandStatus {
    InProgress,
    ReadyToExport,
    Exported,
}

impl WristbandStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::InProgress => "in_progress",
            Self::ReadyToExport => "ready_to_export",
            Self::Exported => "exported",
        }
    }

    pub(crate) fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "in_progress" => Ok(Self::InProgress),
            "ready_to_export" => Ok(Self::ReadyToExport),
            "exported" => Ok(Self::Exported),
            other => Err(DomainError::UnknownValue {
                field: "status",
                value: other.to_owned(),
            }),
        }
    }
}

/// The operator-editable settings of a wristband.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WristbandSettings {
    pub(crate) name: WristbandName,
    pub(crate) description: WristbandDescription,
    pub(crate) category: Category,
    pub(crate) material: Material,
    pub(crate) quantity: Quantity,
    pub(crate) security_cut: SecurityCut,
}

/// A wristband as stored. Timestamps are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wristband {
    pub(crate) id: WristbandId,
    pub(crate) project_id: ProjectId,
    pub(crate) settings: WristbandSettings,
    pub(crate) status: WristbandStatus,
    pub(crate) created_at_ms: i64,
    pub(crate) updated_at_ms: i64,
}

impl Wristband {
    /// A new wristband in `project_id`, starting `InProgress`.
    pub(crate) fn new(project_id: ProjectId, settings: WristbandSettings, now_ms: i64) -> Self {
        Self {
            id: WristbandId::new(),
            project_id,
            settings,
            status: WristbandStatus::InProgress,
            created_at_ms: now_ms,
            updated_at_ms: now_ms,
        }
    }

    /// Replaces the settings and marks the wristband updated.
    pub(crate) fn edit(&mut self, settings: WristbandSettings, now_ms: i64) {
        self.settings = settings;
        self.updated_at_ms = now_ms;
    }
}
