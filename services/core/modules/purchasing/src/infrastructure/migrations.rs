//! Purchasing documents: schema step 1 is the final shape of Console's SQLite
//! schema, with audit columns and a version on every document.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    "CREATE TABLE purchasing.orders (
        id TEXT PRIMARY KEY,
        number TEXT NOT NULL UNIQUE,
        year BIGINT NOT NULL,
        sequence BIGINT NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('draft', 'sent', 'closed', 'cancelled')),
        deleted BOOLEAN NOT NULL DEFAULT FALSE CHECK (NOT deleted OR status = 'draft'),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days BIGINT NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        expected_date TEXT,
        tax_rate_bp BIGINT CHECK (tax_rate_bp BETWEEN 0 AND 10000),
        total_sen BIGINT NOT NULL DEFAULT 0 CHECK (total_sen >= 0),
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );

    CREATE TABLE purchasing.order_lines (
        id TEXT PRIMARY KEY,
        order_id TEXT NOT NULL REFERENCES purchasing.orders(id) ON DELETE CASCADE,
        position BIGINT NOT NULL CHECK (position >= 0),
        item_id TEXT NOT NULL,
        item_code TEXT NOT NULL,
        item_name TEXT NOT NULL,
        uom TEXT NOT NULL,
        description TEXT NOT NULL,
        quantity_milli BIGINT NOT NULL CHECK (quantity_milli BETWEEN 1 AND 1000000000),
        unit_price_sen BIGINT NOT NULL CHECK (unit_price_sen >= 0),
        discount_bp BIGINT NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL,
        UNIQUE (order_id, position)
    );
    CREATE INDEX purchasing_order_lines_by_item ON purchasing.order_lines (item_id);

    CREATE TABLE purchasing.receipts (
        id TEXT PRIMARY KEY,
        number TEXT NOT NULL UNIQUE,
        year BIGINT NOT NULL,
        sequence BIGINT NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('draft', 'received', 'void')),
        deleted BOOLEAN NOT NULL DEFAULT FALSE CHECK (NOT deleted OR status = 'draft'),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days BIGINT NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        order_id TEXT NOT NULL REFERENCES purchasing.orders(id),
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX purchasing_receipts_by_order ON purchasing.receipts (order_id);
    CREATE TABLE purchasing.receipt_lines (
        document_id TEXT NOT NULL REFERENCES purchasing.receipts(id) ON DELETE CASCADE,
        order_line_id TEXT NOT NULL REFERENCES purchasing.order_lines(id),
        quantity_milli BIGINT NOT NULL CHECK (quantity_milli > 0),
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL,
        PRIMARY KEY (document_id, order_line_id)
    );
    CREATE INDEX purchasing_receipt_lines_by_order ON purchasing.receipt_lines (order_line_id);

    CREATE TABLE purchasing.bills (
        id TEXT PRIMARY KEY,
        number TEXT NOT NULL UNIQUE,
        year BIGINT NOT NULL,
        sequence BIGINT NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'void')),
        deleted BOOLEAN NOT NULL DEFAULT FALSE CHECK (NOT deleted OR status = 'draft'),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days BIGINT NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        order_id TEXT NOT NULL REFERENCES purchasing.orders(id),
        invoice_number TEXT NOT NULL,
        due_date TEXT NOT NULL,
        total_sen BIGINT NOT NULL DEFAULT 0 CHECK (total_sen >= 0),
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX purchasing_bills_by_order ON purchasing.bills (order_id);
    CREATE TABLE purchasing.bill_lines (
        document_id TEXT NOT NULL REFERENCES purchasing.bills(id) ON DELETE CASCADE,
        order_line_id TEXT NOT NULL REFERENCES purchasing.order_lines(id),
        quantity_milli BIGINT NOT NULL CHECK (quantity_milli > 0),
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL,
        PRIMARY KEY (document_id, order_line_id)
    );
    CREATE INDEX purchasing_bill_lines_by_order ON purchasing.bill_lines (order_line_id);

    CREATE TABLE purchasing.payments (
        id TEXT PRIMARY KEY,
        number TEXT NOT NULL UNIQUE,
        year BIGINT NOT NULL,
        sequence BIGINT NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('recorded', 'void')),
        deleted BOOLEAN NOT NULL DEFAULT FALSE CHECK (NOT deleted),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days BIGINT NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        bill_id TEXT NOT NULL REFERENCES purchasing.bills(id),
        total_sen BIGINT NOT NULL CHECK (total_sen > 0),
        method TEXT NOT NULL CHECK (method IN ('cash', 'transfer', 'other')),
        reference TEXT NOT NULL,
        version BIGINT NOT NULL DEFAULT 1,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX purchasing_payments_by_bill ON purchasing.payments (bill_id);
    CREATE UNIQUE INDEX purchasing_orders_by_sequence ON purchasing.orders (year, sequence);
    CREATE INDEX purchasing_orders_by_supplier ON purchasing.orders (supplier_id) WHERE NOT deleted;
    CREATE UNIQUE INDEX purchasing_receipts_by_sequence ON purchasing.receipts (year, sequence);
    CREATE INDEX purchasing_receipts_by_supplier ON purchasing.receipts (supplier_id) WHERE NOT deleted;
    CREATE UNIQUE INDEX purchasing_bills_by_sequence ON purchasing.bills (year, sequence);
    CREATE INDEX purchasing_bills_by_supplier ON purchasing.bills (supplier_id) WHERE NOT deleted;
    CREATE UNIQUE INDEX purchasing_payments_by_sequence ON purchasing.payments (year, sequence);
    CREATE INDEX purchasing_payments_by_supplier ON purchasing.payments (supplier_id) WHERE NOT deleted;",
)];
