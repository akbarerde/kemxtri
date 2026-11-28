//! SQLite storage for customers and suppliers.

use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};

use crate::{PartnerDto, PartnerInput, PartnerKind, domain::PartnerId};

const COLUMNS: &str = "id, kind, code, name, contact_person, phone, email, address, city,
    tax_id, payment_terms_days, notes, active, created_at_ms, updated_at_ms";

pub(crate) struct SqlitePartners<'a>(&'a Connection);

impl<'a> SqlitePartners<'a> {
    pub(crate) fn new(conn: &'a Connection) -> Self {
        Self(conn)
    }

    /// A savepoint also works inside a caller's transaction.
    pub(crate) fn atomically<T, E: From<rusqlite::Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.0.execute_batch("SAVEPOINT partners_op")?;
        let result = f().and_then(|out| {
            self.0.execute_batch("RELEASE partners_op")?;
            Ok(out)
        });
        if result.is_err() {
            let _ = self
                .0
                .execute_batch("ROLLBACK TO partners_op; RELEASE partners_op");
        }
        result
    }

    pub(crate) fn list(&self, kind: PartnerKind) -> rusqlite::Result<Vec<PartnerDto>> {
        let mut stmt = self.0.prepare(&format!(
            "SELECT {COLUMNS} FROM partners_partners WHERE kind = ?1 ORDER BY name_key, code"
        ))?;
        stmt.query_map([kind_key(kind)], read_partner)?.collect()
    }

    pub(crate) fn has_partners(&self) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM partners_partners)",
            [],
            |row| row.get(0),
        )
    }

    pub(crate) fn find(&self, id: PartnerId) -> rusqlite::Result<Option<PartnerDto>> {
        self.0
            .query_row(
                &format!("SELECT {COLUMNS} FROM partners_partners WHERE id = ?1"),
                [id.to_string()],
                read_partner,
            )
            .optional()
    }

    pub(crate) fn code_keys(&self, kind: PartnerKind) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self
            .0
            .prepare("SELECT code_key FROM partners_partners WHERE kind = ?1")?;
        stmt.query_map([kind_key(kind)], |row| row.get(0))?
            .collect()
    }

    pub(crate) fn insert(
        &self,
        id: PartnerId,
        kind: PartnerKind,
        input: &PartnerInput,
        now: i64,
    ) -> rusqlite::Result<PartnerDto> {
        self.0.query_one(
            &format!(
                "INSERT INTO partners_partners
                (id, kind, code, code_key, name, name_key, contact_person, phone, email,
                 address, city, tax_id, payment_terms_days, notes, created_at_ms, updated_at_ms)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?15)
                RETURNING {COLUMNS}"
            ),
            params![
                id.to_string(),
                kind_key(kind),
                input.code,
                input.code.to_lowercase(),
                input.name,
                input.name.to_lowercase(),
                input.contact_person,
                input.phone,
                input.email,
                input.address,
                input.city,
                input.tax_id,
                input.payment_terms_days,
                input.notes,
                now,
            ],
            read_partner,
        )
    }

    pub(crate) fn update(
        &self,
        id: PartnerId,
        input: &PartnerInput,
        now: i64,
    ) -> rusqlite::Result<Option<PartnerDto>> {
        self.0
            .query_one(
                &format!(
                    "UPDATE partners_partners SET code = ?2, code_key = ?3, name = ?4, name_key = ?5,
                     contact_person = ?6, phone = ?7, email = ?8, address = ?9, city = ?10,
                     tax_id = ?11, payment_terms_days = ?12, notes = ?13, updated_at_ms = ?14
                     WHERE id = ?1 RETURNING {COLUMNS}"
                ),
                params![
                    id.to_string(),
                    input.code,
                    input.code.to_lowercase(),
                    input.name,
                    input.name.to_lowercase(),
                    input.contact_person,
                    input.phone,
                    input.email,
                    input.address,
                    input.city,
                    input.tax_id,
                    input.payment_terms_days,
                    input.notes,
                    now,
                ],
                read_partner,
            )
            .optional()
    }

    pub(crate) fn set_active(
        &self,
        id: PartnerId,
        active: bool,
        now: i64,
    ) -> rusqlite::Result<Option<PartnerDto>> {
        self.0
            .query_one(
                &format!(
                    "UPDATE partners_partners SET active = ?2, updated_at_ms = ?3
                     WHERE id = ?1 RETURNING {COLUMNS}"
                ),
                params![id.to_string(), active, now],
                read_partner,
            )
            .optional()
    }

    pub(crate) fn delete(&self, id: PartnerId) -> rusqlite::Result<()> {
        self.0.execute(
            "DELETE FROM partners_partners WHERE id = ?1",
            [id.to_string()],
        )?;
        Ok(())
    }
}

pub(crate) fn is_duplicate(error: &rusqlite::Error) -> bool {
    error
        .sqlite_error()
        .is_some_and(|error| error.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE)
}

fn kind_key(kind: PartnerKind) -> &'static str {
    match kind {
        PartnerKind::Customer => "customer",
        PartnerKind::Supplier => "supplier",
    }
}

fn read_partner(row: &Row<'_>) -> rusqlite::Result<PartnerDto> {
    let kind = match row.get_ref(1)?.as_str()? {
        "customer" => PartnerKind::Customer,
        "supplier" => PartnerKind::Supplier,
        other => {
            return Err(rusqlite::Error::FromSqlConversionFailure(
                1,
                Type::Text,
                format!("Unknown partner kind: {other}").into(),
            ));
        }
    };
    Ok(PartnerDto {
        id: row.get(0)?,
        kind,
        code: row.get(2)?,
        name: row.get(3)?,
        contact_person: row.get(4)?,
        phone: row.get(5)?,
        email: row.get(6)?,
        address: row.get(7)?,
        city: row.get(8)?,
        tax_id: row.get(9)?,
        payment_terms_days: row.get(10)?,
        notes: row.get(11)?,
        active: row.get(12)?,
        created_at_ms: row.get::<_, i64>(13)? as f64,
        updated_at_ms: row.get::<_, i64>(14)? as f64,
    })
}
