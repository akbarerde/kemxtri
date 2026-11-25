//! Schema steps for the `inventory_` tables.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    // Items by category. A name is unique within its category, ignoring
    // case. The three papers the shop prints on start the Material category.
    "CREATE TABLE inventory_items (
        id TEXT PRIMARY KEY NOT NULL,
        name TEXT NOT NULL,
        name_key TEXT NOT NULL,
        category TEXT NOT NULL,
        category_key TEXT NOT NULL,
        created_at_ms INTEGER NOT NULL,
        updated_at_ms INTEGER NOT NULL
    ) STRICT;
    CREATE UNIQUE INDEX inventory_items_by_name ON inventory_items (category_key, name_key);
    INSERT INTO inventory_items
        (id, name, name_key, category, category_key, created_at_ms, updated_at_ms)
    VALUES
        ('019ac1a0-0000-7000-8000-000000000001', 'Art Paper', 'art paper',
            'Material', 'material', CAST(strftime('%s', 'now') AS INTEGER) * 1000,
            CAST(strftime('%s', 'now') AS INTEGER) * 1000),
        ('019ac1a0-0000-7000-8000-000000000002', 'LMO Paper', 'lmo paper',
            'Material', 'material', CAST(strftime('%s', 'now') AS INTEGER) * 1000,
            CAST(strftime('%s', 'now') AS INTEGER) * 1000),
        ('019ac1a0-0000-7000-8000-000000000003', 'Tyvek® Paper', 'tyvek® paper',
            'Material', 'material', CAST(strftime('%s', 'now') AS INTEGER) * 1000,
            CAST(strftime('%s', 'now') AS INTEGER) * 1000);",
)];
