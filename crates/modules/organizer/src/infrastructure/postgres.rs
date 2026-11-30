use ::postgres::Error;
use kemxtri_postgres::{Audit, Tx};
use serde_json::Value;

pub(crate) struct PgOrganizer<'a, 'b> {
    pub(crate) tx: &'a Tx<'b>,
    pub(crate) audit: &'a Audit,
}

impl PgOrganizer<'_, '_> {
    pub(crate) fn atomically<T, E: From<Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.tx.atomically("organizer_op", f)
    }

    /// The newest table in `state`.
    pub(crate) fn price_json(&self, state: &str) -> Result<Option<Value>, Error> {
        self.tx
            .query_opt(
                "SELECT json FROM organizer.price_tables WHERE state = $1
                 ORDER BY version DESC LIMIT 1",
                &[&state],
            )?
            .map(|row| row.try_get(0))
            .transpose()
    }

    /// The draft's save count, its row locked; `None` without a draft.
    pub(crate) fn draft_revision(&self) -> Result<Option<i64>, Error> {
        self.tx
            .query_opt(
                "SELECT revision FROM organizer.price_tables WHERE state = 'draft' FOR UPDATE",
                &[],
            )?
            .map(|row| row.try_get(0))
            .transpose()
    }

    pub(crate) fn save_draft(&self, json: &Value, now: i64) -> Result<(), Error> {
        self.tx.execute(
            "INSERT INTO organizer.price_tables
                (version, json, state, saved_at_ms, changed_by, changed_at_ms)
             VALUES (0, $1, 'draft', $2, $3, $4)
             ON CONFLICT (state) WHERE state = 'draft'
             DO UPDATE SET json = EXCLUDED.json, saved_at_ms = EXCLUDED.saved_at_ms,
                 revision = price_tables.revision + 1,
                 changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms",
            &[&json, &now, &self.audit.user_id, &self.audit.at_ms],
        )?;
        Ok(())
    }

    pub(crate) fn published_version(&self) -> Result<Option<u32>, Error> {
        let version: Option<i64> = self
            .tx
            .query_one(
                "SELECT MAX(version) FROM organizer.price_tables WHERE state = 'published'",
                &[],
            )?
            .try_get(0)?;
        Ok(version.map(|version| version as u32))
    }

    pub(crate) fn publish_draft(&self, version: u32, json: &Value, now: i64) -> Result<(), Error> {
        self.tx.execute(
            "UPDATE organizer.price_tables SET version = $1, json = $2, state = 'published',
                 saved_at_ms = $3, changed_by = $4, changed_at_ms = $5
             WHERE state = 'draft'",
            &[
                &i64::from(version),
                &json,
                &now,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }
}
