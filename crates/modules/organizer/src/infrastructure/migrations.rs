//! Schema for the Console organizer module.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    r#"CREATE TABLE portal_settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        server_url TEXT NOT NULL DEFAULT '',
        token TEXT NOT NULL DEFAULT '',
        enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
        event_cursor INTEGER NOT NULL DEFAULT 0,
        last_sync_ms INTEGER,
        last_error TEXT NOT NULL DEFAULT ''
    ) STRICT;
    INSERT INTO portal_settings (id) VALUES (1);

    CREATE TABLE portal_price_tables (
        version INTEGER PRIMARY KEY,
        json TEXT NOT NULL,
        state TEXT NOT NULL CHECK (state IN ('draft','published')),
        saved_at_ms INTEGER NOT NULL
    ) STRICT;
    CREATE UNIQUE INDEX portal_one_price_draft ON portal_price_tables (state)
        WHERE state = 'draft';

    CREATE TABLE portal_outbox (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        key TEXT NOT NULL UNIQUE,
        kind TEXT NOT NULL,
        body TEXT NOT NULL,
        created_at_ms INTEGER NOT NULL,
        attempts INTEGER NOT NULL DEFAULT 0,
        last_error TEXT NOT NULL DEFAULT ''
    ) STRICT;"#,
)];
