use kemxtri_kernel::clock::Clock;
use kemxtri_portal_core::{
    price::{PriceError, PriceTable, check_table},
    protocol::PublishPrices,
};
use rusqlite::Connection;

use crate::{
    OutboxItem, PortalError, PortalSettingsDto, PortalSettingsInput,
    domain::{server_url, starter_price_table, valid_token},
    infrastructure::sqlite::SqlitePortal,
};

pub struct Portal<'a> {
    repo: SqlitePortal<'a>,
    clock: &'a dyn Clock,
}

impl<'a> Portal<'a> {
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqlitePortal(conn),
            clock,
        }
    }

    pub fn settings(&self) -> Result<PortalSettingsDto, PortalError> {
        let settings = self.repo.settings()?;
        Ok(PortalSettingsDto {
            server_url: settings.server_url,
            has_token: !settings.token.is_empty(),
            enabled: settings.enabled,
            last_sync_ms: settings.last_sync_ms.map(|ms| ms as f64),
            last_error: settings.last_error,
        })
    }

    pub fn save_settings(&self, input: &PortalSettingsInput) -> Result<(), PortalError> {
        let (url, token) = self.connection_values(input, input.enabled)?;
        Ok(self.repo.update_settings(&url, &token, input.enabled)?)
    }

    /// Values for a connection test, without changing the saved settings.
    pub fn test_connection_values(
        &self,
        input: &PortalSettingsInput,
    ) -> Result<(String, String), PortalError> {
        self.connection_values(input, true)
    }

    fn connection_values(
        &self,
        input: &PortalSettingsInput,
        require_complete: bool,
    ) -> Result<(String, String), PortalError> {
        let url = server_url(&input.server_url).ok_or(PortalError::ServerUrl)?;
        if require_complete && url.is_empty() {
            return Err(PortalError::ServerUrl);
        }
        let token = match &input.token {
            Some(value) => value.trim().to_owned(),
            None => self.repo.settings()?.token,
        };
        if !valid_token(&token) || (require_complete && token.is_empty()) {
            return Err(PortalError::Token);
        }
        Ok((url, token))
    }

    pub fn connection(&self) -> Result<Option<(String, String)>, PortalError> {
        let settings = self.repo.settings()?;
        Ok(
            (settings.enabled && !settings.server_url.is_empty() && !settings.token.is_empty())
                .then_some((settings.server_url, settings.token)),
        )
    }

    pub fn record_sync(&self, result: Result<(), String>) -> Result<(), PortalError> {
        match result {
            Ok(()) => self.repo.record_sync(Some(self.clock.now_unix_ms()), "")?,
            Err(error) => self.repo.record_sync(None, &error)?,
        }
        Ok(())
    }

    pub fn price_draft(&self, materials: &[String]) -> Result<PriceTable, PortalError> {
        if let Some(json) = self.repo.price_json("draft")? {
            return Ok(serde_json::from_str(&json)?);
        }
        if let Some(json) = self.repo.price_json("published")? {
            return Ok(serde_json::from_str(&json)?);
        }
        Ok(starter_price_table(materials))
    }

    pub fn save_price_draft(&self, mut table: PriceTable) -> Result<(), PortalError> {
        check_table(&table)?;
        table.version = 0;
        table.published_at_ms = 0.0;
        let json = serde_json::to_string(&table)?;
        Ok(self.repo.save_draft(&json, self.clock.now_unix_ms())?)
    }

    pub fn publish_prices(&self) -> Result<u32, PortalError> {
        self.repo.0.execute_batch("SAVEPOINT portal_publish")?;
        let result = self.publish().and_then(|version| {
            self.repo.0.execute_batch("RELEASE portal_publish")?;
            Ok(version)
        });
        if result.is_err() {
            self.repo
                .0
                .execute_batch("ROLLBACK TO portal_publish; RELEASE portal_publish")?;
        }
        result
    }

    fn publish(&self) -> Result<u32, PortalError> {
        let json = self.repo.price_json("draft")?.ok_or(PortalError::NoDraft)?;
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
    ) -> Result<u32, PortalError> {
        self.repo.0.execute_batch("SAVEPOINT portal_renumber")?;
        let result = self
            .renumber(outbox_id, server_version)
            .and_then(|version| {
                self.repo.0.execute_batch("RELEASE portal_renumber")?;
                Ok(version)
            });
        if result.is_err() {
            self.repo
                .0
                .execute_batch("ROLLBACK TO portal_renumber; RELEASE portal_renumber")?;
        }
        result
    }

    fn renumber(&self, outbox_id: &str, server_version: u32) -> Result<u32, PortalError> {
        let body = self
            .repo
            .outbox_body(outbox_id)?
            .ok_or(PortalError::NoDraft)?;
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

    pub fn published_version(&self) -> Result<Option<u32>, PortalError> {
        Ok(self.repo.published_version()?)
    }

    pub fn has_pending_prices(&self) -> Result<bool, PortalError> {
        Ok(self.repo.has_pending_prices()?)
    }

    pub fn outbox_next(&self) -> Result<Option<OutboxItem>, PortalError> {
        Ok(self.repo.outbox_next()?)
    }

    pub fn outbox_done(&self, id: &str) -> Result<(), PortalError> {
        Ok(self.repo.outbox_done(id)?)
    }

    pub fn outbox_failed(&self, id: &str, error: &str) -> Result<(), PortalError> {
        Ok(self.repo.outbox_failed(id, error)?)
    }
}
