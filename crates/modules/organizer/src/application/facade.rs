use kemxtri_kernel::clock::Clock;
use kemxtri_organizer_core::price::{PriceError, PriceTable, check_table};
use kemxtri_postgres::{Audit, Tx, expected_version};

use crate::{OrganizerError, domain::starter_price_table, infrastructure::postgres::PgOrganizer};

/// The price table Console edits: one draft, and the published versions.
pub struct Organizer<'a, 'b> {
    repo: PgOrganizer<'a, 'b>,
    clock: &'a dyn Clock,
}

impl<'a, 'b> Organizer<'a, 'b> {
    pub fn new(tx: &'a Tx<'b>, clock: &'a dyn Clock, audit: &'a Audit) -> Self {
        Self {
            repo: PgOrganizer { tx, audit },
            clock,
        }
    }

    pub fn price_draft(&self, materials: &[String]) -> Result<PriceTable, OrganizerError> {
        if let Some(json) = self.repo.price_json("draft")? {
            return Ok(serde_json::from_value(json)?);
        }
        if let Some(json) = self.repo.price_json("published")? {
            return Ok(serde_json::from_value(json)?);
        }
        Ok(starter_price_table(materials))
    }

    /// How many times the draft was saved (0 without a draft): what an editor
    /// sends back as the version it loaded.
    pub fn draft_revision(&self) -> Result<f64, OrganizerError> {
        Ok(self.repo.draft_revision()?.unwrap_or(0) as f64)
    }

    /// Saves the draft. `expected` is the revision the editor loaded;
    /// `None` skips the check.
    pub fn save_price_draft(
        &self,
        mut table: PriceTable,
        expected: Option<f64>,
    ) -> Result<(), OrganizerError> {
        check_table(&table)?;
        table.version = 0;
        table.published_at_ms = 0.0;
        let json = serde_json::to_value(&table)?;
        self.repo.atomically(|| {
            let current = self.repo.draft_revision()?.unwrap_or(0);
            if expected_version(expected).is_some_and(|expected| expected != current) {
                return Err(OrganizerError::VersionConflict);
            }
            Ok(self.repo.save_draft(&json, self.clock.now_unix_ms())?)
        })
    }

    pub fn publish_prices(&self) -> Result<u32, OrganizerError> {
        self.repo.atomically(|| self.publish())
    }

    fn publish(&self) -> Result<u32, OrganizerError> {
        // Locks the draft: a second publication finds none and is refused.
        self.repo.draft_revision()?.ok_or(OrganizerError::NoDraft)?;
        let json = self
            .repo
            .price_json("draft")?
            .ok_or(OrganizerError::NoDraft)?;
        let now = self.clock.now_unix_ms();
        let mut table: PriceTable = serde_json::from_value(json)?;
        let version = self
            .published_version()?
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(PriceError::TooLarge)?;
        table.version = version;
        table.published_at_ms = now as f64;
        self.repo
            .publish_draft(version, &serde_json::to_value(&table)?, now)?;
        Ok(version)
    }

    pub fn published_version(&self) -> Result<Option<u32>, OrganizerError> {
        Ok(self.repo.published_version()?)
    }
}
