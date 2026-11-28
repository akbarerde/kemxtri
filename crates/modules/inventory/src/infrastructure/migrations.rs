//! Schema steps for the `inventory_` tables.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[
    (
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
    ),
    (
        2,
        // Keep the item's identity and labels even after it is renamed or deleted.
        "CREATE TABLE inventory_stock_movements (
            id INTEGER PRIMARY KEY,
            item_id TEXT NOT NULL,
            item_name TEXT NOT NULL,
            item_category TEXT NOT NULL,
            delta INTEGER NOT NULL CHECK (delta != 0 AND delta BETWEEN -4294967295 AND 4294967295),
            balance_after INTEGER NOT NULL CHECK (balance_after BETWEEN 0 AND 4294967295),
            note TEXT NOT NULL,
            recorded_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX inventory_stock_movements_by_item ON inventory_stock_movements (item_id, id);",
    ),
    (
        3,
        "CREATE TABLE inventory_categories (
            category_key TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL
        ) STRICT;
        INSERT INTO inventory_categories VALUES ('material', 'Material');
        INSERT OR IGNORE INTO inventory_categories
            SELECT category_key, MIN(category) FROM inventory_items GROUP BY category_key;
        CREATE TABLE inventory_wristband_allocations (
            wristband_id TEXT PRIMARY KEY NOT NULL,
            item_id TEXT NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
            quantity INTEGER NOT NULL CHECK (quantity > 0)
        ) STRICT;
        CREATE INDEX inventory_wristband_allocations_by_item
            ON inventory_wristband_allocations(item_id);",
    ),
    (
        4,
        "ALTER TABLE inventory_items ADD COLUMN uom TEXT NOT NULL DEFAULT 'pcs'
            CHECK (length(trim(uom)) BETWEEN 1 AND 16);",
    ),
    (
        5,
        "ALTER TABLE inventory_categories ADD COLUMN description TEXT NOT NULL DEFAULT '';
        ALTER TABLE inventory_categories ADD COLUMN uom TEXT NOT NULL DEFAULT 'pcs'
            CHECK (uom IN ('pcs', 'sheet'));",
    ),
    (
        6,
        "CREATE TABLE inventory_categories_v6 (
            category_key TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            uom TEXT NOT NULL DEFAULT 'pcs' CHECK (length(trim(uom)) BETWEEN 1 AND 16)
        ) STRICT;
        INSERT INTO inventory_categories_v6 (category_key, name, description, uom)
            SELECT category_key, name, description, uom FROM inventory_categories;
        DROP TABLE inventory_categories;
        ALTER TABLE inventory_categories_v6 RENAME TO inventory_categories;",
    ),
    (
        7,
        "ALTER TABLE inventory_items ADD COLUMN specifications TEXT NOT NULL DEFAULT ''
            CHECK (length(specifications) <= 240);",
    ),
    (
        8,
        "ALTER TABLE inventory_categories ADD COLUMN parent_key TEXT
            REFERENCES inventory_categories(category_key) ON UPDATE CASCADE ON DELETE RESTRICT;
        CREATE INDEX inventory_categories_by_parent ON inventory_categories(parent_key);",
    ),
    (
        9,
        // Step 3 gained the allocations table after a development build had
        // already applied it without one (applied steps never change), so
        // databases that ran that build get it here. Elsewhere this is a no-op.
        "CREATE TABLE IF NOT EXISTS inventory_wristband_allocations (
            wristband_id TEXT PRIMARY KEY NOT NULL,
            item_id TEXT NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
            quantity INTEGER NOT NULL CHECK (quantity > 0)
        ) STRICT;
        CREATE INDEX IF NOT EXISTS inventory_wristband_allocations_by_item
            ON inventory_wristband_allocations(item_id);",
    ),
    (
        10,
        // Item codes (backfilled ITM-0001… by age) and minimum stock.
        "ALTER TABLE inventory_items ADD COLUMN code TEXT NOT NULL DEFAULT '';
        ALTER TABLE inventory_items ADD COLUMN code_key TEXT NOT NULL DEFAULT '';
        ALTER TABLE inventory_items ADD COLUMN min_stock_milli INTEGER NOT NULL DEFAULT 0
            CHECK (min_stock_milli >= 0);
        UPDATE inventory_items SET code = (
            SELECT 'ITM-' || printf('%04d', ordered.n) FROM (
                SELECT id AS item, row_number() OVER (ORDER BY created_at_ms, id) AS n
                FROM inventory_items
            ) AS ordered WHERE ordered.item = inventory_items.id
        );
        UPDATE inventory_items SET code_key = lower(code);
        CREATE UNIQUE INDEX inventory_items_by_code ON inventory_items (code_key);",
    ),
    (
        11,
        // Typed movements in thousandths, with cost, value and a reference.
        "CREATE TABLE inventory_stock_movements_v11 (
            id INTEGER PRIMARY KEY,
            item_id TEXT NOT NULL,
            item_code TEXT NOT NULL,
            item_name TEXT NOT NULL,
            item_category TEXT NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('in', 'out', 'opname', 'production')),
            qty_milli INTEGER NOT NULL CHECK (qty_milli != 0),
            balance_after_milli INTEGER NOT NULL CHECK (balance_after_milli >= 0),
            unit_cost_sen INTEGER NOT NULL DEFAULT 0 CHECK (unit_cost_sen >= 0),
            value_sen INTEGER NOT NULL DEFAULT 0,
            value_after_sen INTEGER NOT NULL DEFAULT 0 CHECK (value_after_sen >= 0),
            reference TEXT NOT NULL DEFAULT '',
            ref_kind TEXT,
            ref_id TEXT,
            note TEXT NOT NULL,
            recorded_at_ms INTEGER NOT NULL
        ) STRICT;
        INSERT INTO inventory_stock_movements_v11
            (id, item_id, item_code, item_name, item_category, kind, qty_milli,
             balance_after_milli, note, recorded_at_ms)
        SELECT movement.id, movement.item_id, COALESCE(item.code, ''), movement.item_name,
            movement.item_category, CASE WHEN movement.delta > 0 THEN 'in' ELSE 'out' END,
            movement.delta * 1000, movement.balance_after * 1000, movement.note,
            movement.recorded_at_ms
        FROM inventory_stock_movements AS movement
        LEFT JOIN inventory_items AS item ON item.id = movement.item_id;
        DROP TABLE inventory_stock_movements;
        ALTER TABLE inventory_stock_movements_v11 RENAME TO inventory_stock_movements;
        CREATE INDEX inventory_stock_movements_by_item ON inventory_stock_movements (item_id, id);",
    ),
    (
        12,
        // Sheets reserved by wristbands still to print. They are derived from
        // the wristbands (rebuilt at startup), so the old per-wristband
        // allocations aren't needed to fill them.
        "CREATE TABLE inventory_reservations (
            wristband_id TEXT PRIMARY KEY NOT NULL,
            item_id TEXT NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
            qty_milli INTEGER NOT NULL CHECK (qty_milli > 0)
        ) STRICT;
        CREATE INDEX inventory_reservations_by_item ON inventory_reservations (item_id);
        DROP TABLE IF EXISTS inventory_wristband_allocations;",
    ),
    (
        13,
        "CREATE TABLE inventory_opnames (
            id TEXT PRIMARY KEY NOT NULL,
            number TEXT NOT NULL UNIQUE,
            status TEXT NOT NULL CHECK (status IN ('draft', 'posted')),
            note TEXT NOT NULL DEFAULT '',
            created_at_ms INTEGER NOT NULL,
            posted_at_ms INTEGER
        ) STRICT;
        CREATE TABLE inventory_opname_lines (
            opname_id TEXT NOT NULL REFERENCES inventory_opnames(id) ON DELETE CASCADE,
            -- No foreign key: a posted opname keeps its lines (with the
            -- item as it was, below) after the item is deleted.
            item_id TEXT NOT NULL,
            counted_milli INTEGER NOT NULL CHECK (counted_milli >= 0),
            system_milli INTEGER,
            item_code TEXT,
            item_name TEXT,
            item_category TEXT,
            uom TEXT,
            PRIMARY KEY (opname_id, item_id)
        ) STRICT;",
    ),
];
