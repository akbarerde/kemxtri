//! Schema steps for the `merge_` tables.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    // R3: a wristband's canvas layout, its elements as JSON.
    "CREATE TABLE merge_layouts (
        wristband_id TEXT PRIMARY KEY NOT NULL,
        elements TEXT NOT NULL,
        saved_at_ms INTEGER NOT NULL
    ) STRICT;",
)];
