//! Schema steps for the `partners` schema.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    "CREATE TABLE partners.partners (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL CHECK (kind IN ('customer', 'supplier')),
        code TEXT NOT NULL,
        code_key TEXT NOT NULL,
        name TEXT NOT NULL,
        name_key TEXT NOT NULL,
        contact_person TEXT NOT NULL,
        phone TEXT NOT NULL,
        email TEXT NOT NULL,
        address TEXT NOT NULL,
        city TEXT NOT NULL,
        tax_id TEXT NOT NULL,
        payment_terms_days BIGINT NOT NULL DEFAULT 0 CHECK (payment_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        active BOOLEAN NOT NULL DEFAULT TRUE,
        created_at_ms BIGINT NOT NULL,
        updated_at_ms BIGINT NOT NULL,
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE UNIQUE INDEX partners_by_code ON partners.partners (kind, code_key);",
)];
