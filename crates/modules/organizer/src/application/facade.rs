use kemxtri_kernel::clock::Clock;
use kemxtri_organizer_core::price::{PriceError, PriceTable, check_table};
use kemxtri_postgres::{Audit, Tx, expected_version};

use crate::{
    OrganizerError,
    domain::{Profile, ProfileInput, is_language, starter_price_table},
    infrastructure::postgres::PgOrganizer,
};

/// The organizer data: business profiles, and the price table Console edits
/// (one draft, and the published versions).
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

    /// The newest published price table, which the dashboard shows.
    pub fn latest_published(&self) -> Result<Option<PriceTable>, OrganizerError> {
        self.repo
            .price_json("published")?
            .map(serde_json::from_value)
            .transpose()
            .map_err(Into::into)
    }

    /// The profile of `user_id`. The first read creates an empty one named
    /// `name` in `language`, so an organizer is never stuck without a profile.
    pub fn profile(
        &self,
        user_id: &str,
        name: &str,
        language: &str,
    ) -> Result<Profile, OrganizerError> {
        if let Some(profile) = self.repo.profile(user_id)? {
            return Ok(profile);
        }
        if !is_language(language) {
            return Err(OrganizerError::InvalidProfile);
        }
        // The account name, within the limits a save checks.
        let name: String = name.trim().chars().take(80).collect();
        self.repo.atomically(|| {
            self.repo.insert_empty_profile(user_id, &name, language)?;
            self.repo
                .profile(user_id)?
                .ok_or_else(|| OrganizerError::Storage("the profile was not created".into()))
        })
    }

    /// Saves the profile of `user_id`; the caller takes the id from the
    /// session, never from the request. `expected` is the version the editor
    /// loaded; `None` skips the check.
    pub fn save_profile(
        &self,
        user_id: &str,
        input: ProfileInput,
        expected: Option<f64>,
    ) -> Result<(), OrganizerError> {
        let input = input.checked()?;
        self.repo.atomically(|| {
            let current = self.repo.profile_version(user_id)?.unwrap_or(0);
            if expected_version(expected).is_some_and(|expected| expected != current) {
                return Err(OrganizerError::VersionConflict);
            }
            Ok(self.repo.save_profile(user_id, &input)?)
        })
    }

    /// The stored language of `user_id`, if the organizer has a profile.
    pub fn stored_language(&self, user_id: &str) -> Result<Option<String>, OrganizerError> {
        Ok(self.repo.stored_language(user_id)?)
    }

    /// Changes the language of an existing profile; no profile, no change.
    pub fn set_language(&self, user_id: &str, language: &str) -> Result<(), OrganizerError> {
        if !is_language(language) {
            return Err(OrganizerError::InvalidProfile);
        }
        Ok(self.repo.set_language(user_id, language)?)
    }
}
