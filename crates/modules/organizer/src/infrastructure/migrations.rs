//! Schema for the organizer module.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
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
)];
