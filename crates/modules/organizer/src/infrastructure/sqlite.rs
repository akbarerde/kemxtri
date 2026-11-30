use rusqlite::{Connection, OptionalExtension, params};

use crate::OutboxItem;

pub(crate) struct StoredSettings {
    pub(crate) server_url: String,
    pub(crate) token: String,
    pub(crate) enabled: bool,
    pub(crate) last_sync_ms: Option<i64>,
    pub(crate) last_error: String,
}

pub(crate) struct SqliteOrganizer<'a>(pub(crate) &'a Connection);

impl SqliteOrganizer<'_> {
    pub(crate) fn settings(&self) -> rusqlite::Result<StoredSettings> {
        self.0.query_row(
            "SELECT server_url, token, enabled, last_sync_ms, last_error
             FROM portal_settings WHERE id = 1",
            [],
            |row| {
                Ok(StoredSettings {
                    server_url: row.get(0)?,
                    token: row.get(1)?,
                    enabled: row.get(2)?,
                    last_sync_ms: row.get(3)?,
                    last_error: row.get(4)?,
                })
            },
        )
    }

    pub(crate) fn update_settings(
        &self,
        url: &str,
        token: &str,
        enabled: bool,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE portal_settings SET server_url = ?1, token = ?2, enabled = ?3,
                last_sync_ms = NULL, last_error = ''
             WHERE id = 1 AND (server_url != ?1 OR token != ?2 OR enabled != ?3)",
            params![url, token, enabled],
        )?;
        Ok(())
    }

    pub(crate) fn record_sync(&self, at: Option<i64>, error: &str) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE portal_settings SET last_sync_ms = COALESCE(?1, last_sync_ms), last_error = ?2
             WHERE id = 1",
            params![at, error],
        )?;
        Ok(())
    }

    pub(crate) fn price_json(&self, state: &str) -> rusqlite::Result<Option<String>> {
        self.0
            .query_row(
                "SELECT json FROM portal_price_tables WHERE state = ?1 ORDER BY version DESC LIMIT 1",
                [state],
                |row| row.get(0),
            )
            .optional()
    }

    pub(crate) fn save_draft(&self, json: &str, now: i64) -> rusqlite::Result<()> {
        self.0.execute(
            "INSERT INTO portal_price_tables (version, json, state, saved_at_ms)
             VALUES (0, ?1, 'draft', ?2)
             ON CONFLICT (state) WHERE state = 'draft'
             DO UPDATE SET json = excluded.json, saved_at_ms = excluded.saved_at_ms",
            params![json, now],
        )?;
        Ok(())
    }

    pub(crate) fn published_version(&self) -> rusqlite::Result<Option<u32>> {
        self.0.query_row(
            "SELECT MAX(version) FROM portal_price_tables WHERE state = 'published'",
            [],
            |row| row.get(0),
        )
    }

    pub(crate) fn publish_draft(
        &self,
        version: u32,
        json: &str,
        now: i64,
        body: &str,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE portal_price_tables SET version = ?1, json = ?2, state = 'published', saved_at_ms = ?3
             WHERE state = 'draft'",
            params![version, json, now],
        )?;
        // The newest table replaces any publication still waiting to be sent.
        self.0
            .execute("DELETE FROM portal_outbox WHERE kind = 'publishPrices'", [])?;
        self.0.execute(
            "INSERT INTO portal_outbox (key, kind, body, created_at_ms)
             VALUES (?1, 'publishPrices', ?2, ?3)",
            params![format!("prices:{version}"), body, now],
        )?;
        Ok(())
    }

    pub(crate) fn outbox_body(&self, id: &str) -> rusqlite::Result<Option<String>> {
        self.0
            .query_row(
                "SELECT body FROM portal_outbox WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()
    }

    pub(crate) fn renumber_published(
        &self,
        old: u32,
        version: u32,
        json: &str,
        outbox_id: &str,
        body: &str,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE portal_price_tables SET version = ?2, json = ?3
             WHERE state = 'published' AND version = ?1",
            params![old, version, json],
        )?;
        self.0.execute(
            "UPDATE portal_outbox SET key = ?2, body = ?3 WHERE id = ?1",
            params![outbox_id, format!("prices:{version}"), body],
        )?;
        Ok(())
    }

    pub(crate) fn has_pending_prices(&self) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM portal_outbox WHERE kind = 'publishPrices')",
            [],
            |row| row.get(0),
        )
    }

    pub(crate) fn outbox_next(&self) -> rusqlite::Result<Option<OutboxItem>> {
        self.0
            .query_row(
                "SELECT CAST(id AS TEXT), key, kind, body FROM portal_outbox ORDER BY id LIMIT 1",
                [],
                |row| {
                    Ok(OutboxItem {
                        id: row.get(0)?,
                        key: row.get(1)?,
                        kind: row.get(2)?,
                        body: row.get(3)?,
                    })
                },
            )
            .optional()
    }

    pub(crate) fn outbox_done(&self, id: &str) -> rusqlite::Result<()> {
        self.0
            .execute("DELETE FROM portal_outbox WHERE id = ?1", [id])?;
        Ok(())
    }

    pub(crate) fn outbox_failed(&self, id: &str, error: &str) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE portal_outbox SET attempts = attempts + 1, last_error = ?2 WHERE id = ?1",
            params![id, error],
        )?;
        Ok(())
    }
}
