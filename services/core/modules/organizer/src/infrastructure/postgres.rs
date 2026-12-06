use ::postgres::Error;
use kemxtri_postgres::{Audit, Tx};
use serde_json::Value;

use crate::domain::{Profile, ProfileInput};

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

    /// The profile of `user_id`, or `None` before the first visit.
    pub(crate) fn profile(&self, user_id: &str) -> Result<Option<Profile>, Error> {
        self.tx
            .query_opt(
                "SELECT name, contact_person, phone, address, city, postal_code, tax_id,
                        language, version
                 FROM organizer.profiles WHERE user_id = $1",
                &[&user_id],
            )?
            .map(|row| {
                Ok(Profile {
                    name: row.try_get(0)?,
                    contact_person: row.try_get(1)?,
                    phone: row.try_get(2)?,
                    address: row.try_get(3)?,
                    city: row.try_get(4)?,
                    postal_code: row.try_get(5)?,
                    tax_id: row.try_get(6)?,
                    language: row.try_get(7)?,
                    version: row.try_get(8)?,
                })
            })
            .transpose()
    }

    /// The profile's save count, its row locked; `None` before the first visit.
    pub(crate) fn profile_version(&self, user_id: &str) -> Result<Option<i64>, Error> {
        self.tx
            .query_opt(
                "SELECT version FROM organizer.profiles WHERE user_id = $1 FOR UPDATE",
                &[&user_id],
            )?
            .map(|row| row.try_get(0))
            .transpose()
    }

    /// Creates the empty profile of a first visit. A concurrent first visit
    /// keeps the row that won.
    pub(crate) fn insert_empty_profile(
        &self,
        user_id: &str,
        name: &str,
        language: &str,
    ) -> Result<(), Error> {
        self.tx.execute(
            "INSERT INTO organizer.profiles
                (user_id, name, language, updated_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $4)
             ON CONFLICT (user_id) DO NOTHING",
            &[
                &user_id,
                &name,
                &language,
                &self.audit.at_ms,
                &self.audit.user_id,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn save_profile(&self, user_id: &str, input: &ProfileInput) -> Result<(), Error> {
        self.tx.execute(
            "INSERT INTO organizer.profiles
                (user_id, name, contact_person, phone, address, city, postal_code, tax_id,
                 language, updated_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $10)
             ON CONFLICT (user_id) DO UPDATE SET
                 name = EXCLUDED.name, contact_person = EXCLUDED.contact_person,
                 phone = EXCLUDED.phone, address = EXCLUDED.address, city = EXCLUDED.city,
                 postal_code = EXCLUDED.postal_code, tax_id = EXCLUDED.tax_id,
                 language = EXCLUDED.language, updated_at_ms = EXCLUDED.updated_at_ms,
                 version = profiles.version + 1,
                 changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms",
            &[
                &user_id,
                &input.name,
                &input.contact_person,
                &input.phone,
                &input.address,
                &input.city,
                &input.postal_code,
                &input.tax_id,
                &input.language,
                &self.audit.at_ms,
                &self.audit.user_id,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn stored_language(&self, user_id: &str) -> Result<Option<String>, Error> {
        self.tx
            .query_opt(
                "SELECT language FROM organizer.profiles WHERE user_id = $1",
                &[&user_id],
            )?
            .map(|row| row.try_get(0))
            .transpose()
    }

    /// Changes the language of an existing profile; no profile, no change.
    pub(crate) fn set_language(&self, user_id: &str, language: &str) -> Result<(), Error> {
        self.tx.execute(
            "UPDATE organizer.profiles SET language = $2, updated_at_ms = $3,
                 changed_by = $4, changed_at_ms = $3
             WHERE user_id = $1",
            &[&user_id, &language, &self.audit.at_ms, &self.audit.user_id],
        )?;
        Ok(())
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
