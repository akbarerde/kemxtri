//! Schema steps for the `dataset_` tables.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    "CREATE TABLE dataset_qr_setups (
        wristband_id TEXT PRIMARY KEY NOT NULL,
        project_id TEXT NOT NULL,
        source TEXT NOT NULL CHECK (source IN ('generated', 'imported', 'manual')),
        prefix TEXT,
        charset TEXT CHECK (charset IN ('hex', 'digits', 'alphanumeric')),
        length INTEGER CHECK (length BETWEEN 4 AND 14),
        updated_at_ms INTEGER NOT NULL,
        CHECK ((source = 'generated') = (prefix IS NOT NULL AND charset IS NOT NULL AND length IS NOT NULL))
    ) STRICT;
    CREATE TABLE dataset_number_formats (
        wristband_id TEXT PRIMARY KEY NOT NULL,
        prefix TEXT NOT NULL,
        digits INTEGER NOT NULL CHECK (digits BETWEEN 1 AND 9),
        start INTEGER NOT NULL CHECK (start BETWEEN 0 AND 999999999),
        updated_at_ms INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE dataset_records (
        wristband_id TEXT NOT NULL,
        no INTEGER NOT NULL CHECK (no >= 1),
        project_id TEXT NOT NULL,
        qr_code TEXT NOT NULL,
        PRIMARY KEY (wristband_id, no),
        UNIQUE (project_id, qr_code)
    ) STRICT;
    CREATE TABLE dataset_issued_codes (
        code TEXT NOT NULL,
        wristband_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        source TEXT NOT NULL CHECK (source IN ('generated', 'imported', 'manual')),
        status TEXT NOT NULL CHECK (status IN ('active', 'retired')),
        issued_at_ms INTEGER NOT NULL,
        retired_at_ms INTEGER,
        PRIMARY KEY (code, wristband_id)
    ) STRICT;
    CREATE INDEX dataset_issued_codes_code ON dataset_issued_codes (code);
    CREATE INDEX dataset_issued_codes_wristband ON dataset_issued_codes (wristband_id, status);
    CREATE TABLE dataset_locks (
        wristband_id TEXT PRIMARY KEY NOT NULL,
        locked_at_ms INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE dataset_lock_events (
        id INTEGER PRIMARY KEY,
        wristband_id TEXT NOT NULL,
        action TEXT NOT NULL CHECK (action IN ('lock', 'unlock')),
        at_ms INTEGER NOT NULL
    ) STRICT;",
)];
