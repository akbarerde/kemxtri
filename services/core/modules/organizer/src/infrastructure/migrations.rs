//! Schema for the organizer module.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[
    (
        1,
        "CREATE TABLE organizer.price_tables (
        version BIGINT PRIMARY KEY,
        json JSONB NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('draft', 'published')),
        saved_at_ms BIGINT NOT NULL,
        -- Counts the saves of the draft, for the editor's stale-save check.
        revision BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE UNIQUE INDEX organizer_one_price_draft ON organizer.price_tables (state)
        WHERE state = 'draft';",
    ),
    (
        2,
        "CREATE TABLE organizer.profiles (
        user_id TEXT PRIMARY KEY REFERENCES accounts.users(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        contact_person TEXT NOT NULL DEFAULT '',
        phone TEXT NOT NULL DEFAULT '',
        address TEXT NOT NULL DEFAULT '',
        city TEXT NOT NULL DEFAULT '',
        postal_code TEXT NOT NULL DEFAULT '',
        tax_id TEXT NOT NULL DEFAULT '',
        language TEXT NOT NULL DEFAULT 'id' CHECK (language IN ('id', 'en')),
        updated_at_ms BIGINT NOT NULL,
        -- Counts the saves, for the editor's stale-save check.
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );",
    ),
];
