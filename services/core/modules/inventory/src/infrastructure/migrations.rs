//! Schema steps for the `inventory` schema. Step 1 is the final shape of
//! Console's SQLite schema (steps 1–13) with audit columns and versions.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    // Items by category. A name is unique within its category, ignoring case,
    // and an item code is unique. Movements are append-only, so they carry no
    // version; the Material category is what wristbands find their sheets by.
    "CREATE TABLE inventory.categories (
        category_key TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        description TEXT NOT NULL DEFAULT '',
        uom TEXT NOT NULL DEFAULT 'pcs' CHECK (length(trim(uom)) BETWEEN 1 AND 16),
        parent_key TEXT REFERENCES inventory.categories(category_key)
            ON UPDATE CASCADE ON DELETE RESTRICT,
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX inventory_categories_by_parent ON inventory.categories (parent_key);
    INSERT INTO inventory.categories (category_key, name, changed_by, changed_at_ms)
        VALUES ('material', 'Material', 'system', 0);

    CREATE TABLE inventory.items (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        name_key TEXT NOT NULL,
        category TEXT NOT NULL,
        category_key TEXT NOT NULL,
        created_at_ms BIGINT NOT NULL,
        updated_at_ms BIGINT NOT NULL,
        uom TEXT NOT NULL DEFAULT 'pcs' CHECK (length(trim(uom)) BETWEEN 1 AND 16),
        specifications TEXT NOT NULL DEFAULT '' CHECK (length(specifications) <= 240),
        code TEXT NOT NULL DEFAULT '',
        code_key TEXT NOT NULL DEFAULT '',
        min_stock_milli BIGINT NOT NULL DEFAULT 0 CHECK (min_stock_milli >= 0),
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE UNIQUE INDEX inventory_items_by_name ON inventory.items (category_key, name_key);
    CREATE UNIQUE INDEX inventory_items_by_code ON inventory.items (code_key);

    CREATE TABLE inventory.stock_movements (
        id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
        item_id TEXT NOT NULL,
        item_code TEXT NOT NULL,
        item_name TEXT NOT NULL,
        item_category TEXT NOT NULL,
        kind TEXT NOT NULL CHECK (kind IN ('in', 'out', 'opname', 'production')),
        qty_milli BIGINT NOT NULL CHECK (qty_milli != 0),
        balance_after_milli BIGINT NOT NULL CHECK (balance_after_milli >= 0),
        unit_cost_sen BIGINT NOT NULL DEFAULT 0 CHECK (unit_cost_sen >= 0),
        value_sen BIGINT NOT NULL DEFAULT 0,
        value_after_sen BIGINT NOT NULL DEFAULT 0 CHECK (value_after_sen >= 0),
        reference TEXT NOT NULL DEFAULT '',
        ref_kind TEXT,
        ref_id TEXT,
        note TEXT NOT NULL,
        recorded_at_ms BIGINT NOT NULL,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX inventory_stock_movements_by_item ON inventory.stock_movements (item_id, id);

    -- Sheets reserved by wristbands still to print. Derived from the studio
    -- directory (rebuilt after an import), so there is no foreign key to it.
    CREATE TABLE inventory.reservations (
        wristband_id TEXT PRIMARY KEY,
        item_id TEXT NOT NULL REFERENCES inventory.items(id) ON DELETE RESTRICT,
        qty_milli BIGINT NOT NULL CHECK (qty_milli > 0),
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX inventory_reservations_by_item ON inventory.reservations (item_id);

    CREATE TABLE inventory.opnames (
        id TEXT PRIMARY KEY,
        number TEXT NOT NULL UNIQUE,
        status TEXT NOT NULL CHECK (status IN ('draft', 'posted')),
        note TEXT NOT NULL DEFAULT '',
        created_at_ms BIGINT NOT NULL,
        posted_at_ms BIGINT,
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE TABLE inventory.opname_lines (
        opname_id TEXT NOT NULL REFERENCES inventory.opnames(id) ON DELETE CASCADE,
        -- No foreign key: a posted opname keeps its lines (with the
        -- item as it was, below) after the item is deleted.
        item_id TEXT NOT NULL,
        counted_milli BIGINT NOT NULL CHECK (counted_milli >= 0),
        system_milli BIGINT,
        item_code TEXT,
        item_name TEXT,
        item_category TEXT,
        uom TEXT,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL,
        PRIMARY KEY (opname_id, item_id)
    );",
)];
