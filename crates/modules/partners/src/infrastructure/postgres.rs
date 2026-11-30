//! PostgreSQL storage for customers and suppliers.

use ::postgres::{
    Row,
    types::{FromSql, Type},
};
use kemxtri_postgres::{Audit, Tx};

use crate::{PartnerDto, PartnerInput, PartnerKind, domain::PartnerId};

const COLUMNS: &str = "id, kind, code, name, contact_person, phone, email, address, city,
    tax_id, payment_terms_days, notes, active, created_at_ms, updated_at_ms, version";

/// What an update did.
pub(crate) enum Saved {
    Done(Box<PartnerDto>),
    Missing,
    /// The record exists, but not at the version the caller loaded.
    Stale,
}

pub(crate) struct PgPartners<'a, 'b>(&'a Tx<'b>);

impl<'a, 'b> PgPartners<'a, 'b> {
    pub(crate) fn new(tx: &'a Tx<'b>) -> Self {
        Self(tx)
    }

    /// A savepoint also works inside a caller's transaction.
    pub(crate) fn atomically<T, E: From<::postgres::Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.0.atomically("partners_op", f)
    }

    pub(crate) fn list(&self, kind: PartnerKind) -> Result<Vec<PartnerDto>, ::postgres::Error> {
        self.0
            .query(
                &format!(
                    "SELECT {COLUMNS} FROM partners.partners WHERE kind = $1
                     ORDER BY name_key COLLATE \"C\", code COLLATE \"C\""
                ),
                &[&kind_key(kind)],
            )?
            .iter()
            .map(read_partner)
            .collect()
    }

    pub(crate) fn has_partners(&self) -> Result<bool, ::postgres::Error> {
        self.0
            .query_one("SELECT EXISTS(SELECT 1 FROM partners.partners)", &[])?
            .try_get(0)
    }

    pub(crate) fn find(&self, id: PartnerId) -> Result<Option<PartnerDto>, ::postgres::Error> {
        self.find_with(id, "")
    }

    /// Like `find`, holding a share lock until commit, so a concurrent
    /// delete waits for this transaction and then sees what it wrote.
    pub(crate) fn find_shared(
        &self,
        id: PartnerId,
    ) -> Result<Option<PartnerDto>, ::postgres::Error> {
        self.find_with(id, " FOR SHARE")
    }

    fn find_with(
        &self,
        id: PartnerId,
        lock: &str,
    ) -> Result<Option<PartnerDto>, ::postgres::Error> {
        self.0
            .query_opt(
                &format!("SELECT {COLUMNS} FROM partners.partners WHERE id = $1{lock}"),
                &[&id.to_string()],
            )?
            .as_ref()
            .map(read_partner)
            .transpose()
    }

    /// Locks the given partners for update, in id order so two callers can't deadlock.
    pub(crate) fn lock(&self, ids: &[String]) -> Result<(), ::postgres::Error> {
        self.0.execute(
            "SELECT id FROM partners.partners WHERE id = ANY($1) ORDER BY id FOR UPDATE",
            &[&ids],
        )?;
        Ok(())
    }

    pub(crate) fn code_keys(&self, kind: PartnerKind) -> Result<Vec<String>, ::postgres::Error> {
        self.0
            .query(
                "SELECT code_key FROM partners.partners WHERE kind = $1",
                &[&kind_key(kind)],
            )?
            .iter()
            .map(|row| row.try_get(0))
            .collect()
    }

    pub(crate) fn insert(
        &self,
        id: PartnerId,
        kind: PartnerKind,
        input: &PartnerInput,
        now: i64,
        audit: &Audit,
    ) -> Result<PartnerDto, ::postgres::Error> {
        let row = self.0.query_one(
            &format!(
                "INSERT INTO partners.partners
                (id, kind, code, code_key, name, name_key, contact_person, phone, email,
                 address, city, tax_id, payment_terms_days, notes, created_at_ms, updated_at_ms,
                 changed_by, changed_at_ms)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $15, $16, $17)
                RETURNING {COLUMNS}"
            ),
            &[
                &id.to_string(),
                &kind_key(kind),
                &input.code,
                &input.code.to_lowercase(),
                &input.name,
                &input.name.to_lowercase(),
                &input.contact_person,
                &input.phone,
                &input.email,
                &input.address,
                &input.city,
                &input.tax_id,
                &i64::from(input.payment_terms_days),
                &input.notes,
                &now,
                &audit.user_id,
                &audit.at_ms,
            ],
        )?;
        read_partner(&row)
    }

    pub(crate) fn update(
        &self,
        id: PartnerId,
        input: &PartnerInput,
        expected: Option<i64>,
        now: i64,
        audit: &Audit,
    ) -> Result<Saved, ::postgres::Error> {
        let row = self.0.query_opt(
            &format!(
                "UPDATE partners.partners SET code = $2, code_key = $3, name = $4, name_key = $5,
                 contact_person = $6, phone = $7, email = $8, address = $9, city = $10,
                 tax_id = $11, payment_terms_days = $12, notes = $13, updated_at_ms = $14,
                 version = version + 1, changed_by = $15, changed_at_ms = $16
                 WHERE id = $1 AND ($17::BIGINT IS NULL OR version = $17) RETURNING {COLUMNS}"
            ),
            &[
                &id.to_string(),
                &input.code,
                &input.code.to_lowercase(),
                &input.name,
                &input.name.to_lowercase(),
                &input.contact_person,
                &input.phone,
                &input.email,
                &input.address,
                &input.city,
                &input.tax_id,
                &i64::from(input.payment_terms_days),
                &input.notes,
                &now,
                &audit.user_id,
                &audit.at_ms,
                &expected,
            ],
        )?;
        self.saved(id, row)
    }

    pub(crate) fn set_active(
        &self,
        id: PartnerId,
        active: bool,
        now: i64,
        audit: &Audit,
    ) -> Result<Saved, ::postgres::Error> {
        let row = self.0.query_opt(
            &format!(
                "UPDATE partners.partners SET active = $2, updated_at_ms = $3,
                 version = version + 1, changed_by = $4, changed_at_ms = $5
                 WHERE id = $1 RETURNING {COLUMNS}"
            ),
            &[&id.to_string(), &active, &now, &audit.user_id, &audit.at_ms],
        )?;
        self.saved(id, row)
    }

    fn saved(&self, id: PartnerId, row: Option<Row>) -> Result<Saved, ::postgres::Error> {
        if let Some(row) = row {
            return Ok(Saved::Done(Box::new(read_partner(&row)?)));
        }
        let exists = self.0.query_opt(
            "SELECT 1 FROM partners.partners WHERE id = $1",
            &[&id.to_string()],
        )?;
        Ok(if exists.is_some() {
            Saved::Stale
        } else {
            Saved::Missing
        })
    }

    pub(crate) fn delete(&self, id: PartnerId) -> Result<(), ::postgres::Error> {
        self.0.execute(
            "DELETE FROM partners.partners WHERE id = $1",
            &[&id.to_string()],
        )?;
        Ok(())
    }
}

fn kind_key(kind: PartnerKind) -> &'static str {
    match kind {
        PartnerKind::Customer => "customer",
        PartnerKind::Supplier => "supplier",
    }
}

/// A `kind` column, refused when it holds anything but a known kind.
struct KindColumn(PartnerKind);

impl<'a> FromSql<'a> for KindColumn {
    fn from_sql(
        ty: &Type,
        raw: &'a [u8],
    ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        match <&str as FromSql>::from_sql(ty, raw)? {
            "customer" => Ok(Self(PartnerKind::Customer)),
            "supplier" => Ok(Self(PartnerKind::Supplier)),
            other => Err(format!("Unknown partner kind: {other}").into()),
        }
    }

    fn accepts(ty: &Type) -> bool {
        <&str as FromSql>::accepts(ty)
    }
}

fn read_partner(row: &Row) -> Result<PartnerDto, ::postgres::Error> {
    Ok(PartnerDto {
        id: row.try_get(0)?,
        kind: row.try_get::<_, KindColumn>(1)?.0,
        code: row.try_get(2)?,
        name: row.try_get(3)?,
        contact_person: row.try_get(4)?,
        phone: row.try_get(5)?,
        email: row.try_get(6)?,
        address: row.try_get(7)?,
        city: row.try_get(8)?,
        tax_id: row.try_get(9)?,
        payment_terms_days: row.try_get::<_, i64>(10)? as u32,
        notes: row.try_get(11)?,
        active: row.try_get(12)?,
        created_at_ms: row.try_get::<_, i64>(13)? as f64,
        updated_at_ms: row.try_get::<_, i64>(14)? as f64,
        version: row.try_get::<_, i64>(15)? as f64,
    })
}
