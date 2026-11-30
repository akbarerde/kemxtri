use kemxtri_kernel::clock::Clock;
use kemxtri_organizer_core::{
    price::{PriceError, PriceTable, check_table},
    protocol::PublishPrices,
};
use rusqlite::Connection;

use crate::{
    OrganizerError, OrganizerSettingsDto, OrganizerSettingsInput, OutboxItem,
    domain::{server_url, starter_price_table, valid_token},
    infrastructure::sqlite::SqliteOrganizer,
};

pub struct Organizer<'a> {
    repo: SqliteOrganizer<'a>,
    clock: &'a dyn Clock,
}

impl<'a> Organizer<'a> {
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqliteOrganizer(conn),
            clock,
        }
    }

    pub fn settings(&self) -> Result<OrganizerSettingsDto, OrganizerError> {
        let settings = self.repo.settings()?;
        Ok(OrganizerSettingsDto {
            server_url: settings.server_url,
            has_token: !settings.token.is_empty(),
            enabled: settings.enabled,
            last_sync_ms: settings.last_sync_ms.map(|ms| ms as f64),
            last_error: settings.last_error,
        })
    }

    pub fn save_settings(&self, input: &OrganizerSettingsInput) -> Result<(), OrganizerError> {
        let (url, token) = self.connection_values(input, input.enabled)?;
        Ok(self.repo.update_settings(&url, &token, input.enabled)?)
    }

    /// Values for a connection test, without changing the saved settings.
    pub fn test_connection_values(
        &self,
        input: &OrganizerSettingsInput,
    ) -> Result<(String, String), OrganizerError> {
        self.connection_values(input, true)
    }

    fn connection_values(
        &self,
        input: &OrganizerSettingsInput,
        require_complete: bool,
    ) -> Result<(String, String), OrganizerError> {
        let url = server_url(&input.server_url).ok_or(OrganizerError::ServerUrl)?;
        if require_complete && url.is_empty() {
            return Err(OrganizerError::ServerUrl);
        }
        let token = match &input.token {
            Some(value) => value.trim().to_owned(),
            None => self.repo.settings()?.token,
        };
        if !valid_token(&token) || (require_complete && token.is_empty()) {
            return Err(OrganizerError::Token);
        }
        Ok((url, token))
    }

    pub fn connection(&self) -> Result<Option<(String, String)>, OrganizerError> {
        let settings = self.repo.settings()?;
        Ok(
            (settings.enabled && !settings.server_url.is_empty() && !settings.token.is_empty())
                .then_some((settings.server_url, settings.token)),
        )
    }

    pub fn record_sync(&self, result: Result<(), String>) -> Result<(), OrganizerError> {
        match result {
            Ok(()) => self.repo.record_sync(Some(self.clock.now_unix_ms()), "")?,
            Err(error) => self.repo.record_sync(None, &error)?,
        }
        Ok(())
    }

    pub fn price_draft(&self, materials: &[String]) -> Result<PriceTable, OrganizerError> {
        if let Some(json) = self.repo.price_json("draft")? {
            return Ok(serde_json::from_str(&json)?);
        }
        if let Some(json) = self.repo.price_json("published")? {
            return Ok(serde_json::from_str(&json)?);
        }
        Ok(starter_price_table(materials))
    }

    pub fn save_price_draft(&self, mut table: PriceTable) -> Result<(), OrganizerError> {
        check_table(&table)?;
        table.version = 0;
        table.published_at_ms = 0.0;
        let json = serde_json::to_string(&table)?;
        Ok(self.repo.save_draft(&json, self.clock.now_unix_ms())?)
    }

    pub fn publish_prices(&self) -> Result<u32, OrganizerError> {
        self.repo.0.execute_batch("SAVEPOINT organizer_publish")?;
        let result = self.publish().and_then(|version| {
            self.repo.0.execute_batch("RELEASE organizer_publish")?;
            Ok(version)
        });
        if result.is_err() {
            self.repo
                .0
                .execute_batch("ROLLBACK TO organizer_publish; RELEASE organizer_publish")?;
        }
        result
    }

    fn publish(&self) -> Result<u32, OrganizerError> {
        let json = self
            .repo
            .price_json("draft")?
            .ok_or(OrganizerError::NoDraft)?;
        let now = self.clock.now_unix_ms();
        let mut table: PriceTable = serde_json::from_str(&json)?;
        let version = self
            .published_version()?
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(PriceError::TooLarge)?;
        table.version = version;
        table.published_at_ms = now as f64;
        let json = serde_json::to_string(&table)?;
        let body = serde_json::to_string(&PublishPrices { table })?;
        self.repo.publish_draft(version, &json, now, &body)?;
        Ok(version)
    }

    /// Gives a pending price publication a version above `server_version`, for a Console
    /// that fell behind the server (restored backup, second device). Returns the new version.
    pub fn renumber_prices(
        &self,
        outbox_id: &str,
        server_version: u32,
    ) -> Result<u32, OrganizerError> {
        self.repo.0.execute_batch("SAVEPOINT organizer_renumber")?;
        let result = self
            .renumber(outbox_id, server_version)
            .and_then(|version| {
                self.repo.0.execute_batch("RELEASE organizer_renumber")?;
                Ok(version)
            });
        if result.is_err() {
            self.repo
                .0
                .execute_batch("ROLLBACK TO organizer_renumber; RELEASE organizer_renumber")?;
        }
        result
    }

    fn renumber(&self, outbox_id: &str, server_version: u32) -> Result<u32, OrganizerError> {
        let body = self
            .repo
            .outbox_body(outbox_id)?
            .ok_or(OrganizerError::NoDraft)?;
        let mut publication: PublishPrices = serde_json::from_str(&body)?;
        let old = publication.table.version;
        let version = self
            .published_version()?
            .unwrap_or(0)
            .max(server_version)
            .checked_add(1)
            .ok_or(PriceError::TooLarge)?;
        publication.table.version = version;
        let json = serde_json::to_string(&publication.table)?;
        let body = serde_json::to_string(&publication)?;
        self.repo
            .renumber_published(old, version, &json, outbox_id, &body)?;
        Ok(version)
    }

    pub fn published_version(&self) -> Result<Option<u32>, OrganizerError> {
        Ok(self.repo.published_version()?)
    }

    pub fn has_pending_prices(&self) -> Result<bool, OrganizerError> {
        Ok(self.repo.has_pending_prices()?)
    }

    pub fn outbox_next(&self) -> Result<Option<OutboxItem>, OrganizerError> {
        Ok(self.repo.outbox_next()?)
    }

    pub fn outbox_done(&self, id: &str) -> Result<(), OrganizerError> {
        Ok(self.repo.outbox_done(id)?)
    }

    pub fn outbox_failed(&self, id: &str, error: &str) -> Result<(), OrganizerError> {
        Ok(self.repo.outbox_failed(id, error)?)
    }
}
