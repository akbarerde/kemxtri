//! Purchasing documents are local to this PC.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(
    1,
    "CREATE TABLE purchasing_orders (
        id TEXT PRIMARY KEY NOT NULL,
        number TEXT NOT NULL UNIQUE,
        year INTEGER NOT NULL,
        sequence INTEGER NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('draft', 'sent', 'closed', 'cancelled')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1) AND (deleted = 0 OR status = 'draft')),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days INTEGER NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        expected_date TEXT,
        tax_rate_bp INTEGER CHECK (tax_rate_bp BETWEEN 0 AND 10000),
        total_sen INTEGER NOT NULL DEFAULT 0 CHECK (total_sen >= 0)
    ) STRICT;

    CREATE TABLE purchasing_order_lines (
        id TEXT PRIMARY KEY NOT NULL,
        order_id TEXT NOT NULL REFERENCES purchasing_orders(id) ON DELETE CASCADE,
        position INTEGER NOT NULL CHECK (position >= 0),
        item_id TEXT NOT NULL,
        item_code TEXT NOT NULL,
        item_name TEXT NOT NULL,
        uom TEXT NOT NULL,
        description TEXT NOT NULL,
        quantity_milli INTEGER NOT NULL CHECK (quantity_milli BETWEEN 1 AND 1000000000),
        unit_price_sen INTEGER NOT NULL CHECK (unit_price_sen >= 0),
        discount_bp INTEGER NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
        UNIQUE (order_id, position)
    ) STRICT;
    CREATE INDEX purchasing_order_lines_by_item ON purchasing_order_lines (item_id);

    CREATE TABLE purchasing_receipts (
        id TEXT PRIMARY KEY NOT NULL,
        number TEXT NOT NULL UNIQUE,
        year INTEGER NOT NULL,
        sequence INTEGER NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('draft', 'received', 'void')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1) AND (deleted = 0 OR status = 'draft')),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days INTEGER NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        order_id TEXT NOT NULL REFERENCES purchasing_orders(id)
    ) STRICT;
    CREATE INDEX purchasing_receipts_by_order ON purchasing_receipts (order_id);
    CREATE TABLE purchasing_receipt_lines (
        document_id TEXT NOT NULL REFERENCES purchasing_receipts(id) ON DELETE CASCADE,
        order_line_id TEXT NOT NULL REFERENCES purchasing_order_lines(id),
        quantity_milli INTEGER NOT NULL CHECK (quantity_milli > 0),
        PRIMARY KEY (document_id, order_line_id)
    ) STRICT;
    CREATE INDEX purchasing_receipt_lines_by_order ON purchasing_receipt_lines (order_line_id);

    CREATE TABLE purchasing_bills (
        id TEXT PRIMARY KEY NOT NULL,
        number TEXT NOT NULL UNIQUE,
        year INTEGER NOT NULL,
        sequence INTEGER NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('draft', 'posted', 'void')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1) AND (deleted = 0 OR status = 'draft')),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days INTEGER NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        order_id TEXT NOT NULL REFERENCES purchasing_orders(id),
        invoice_number TEXT NOT NULL,
        due_date TEXT NOT NULL,
        total_sen INTEGER NOT NULL DEFAULT 0 CHECK (total_sen >= 0)
    ) STRICT;
    CREATE INDEX purchasing_bills_by_order ON purchasing_bills (order_id);
    CREATE TABLE purchasing_bill_lines (
        document_id TEXT NOT NULL REFERENCES purchasing_bills(id) ON DELETE CASCADE,
        order_line_id TEXT NOT NULL REFERENCES purchasing_order_lines(id),
        quantity_milli INTEGER NOT NULL CHECK (quantity_milli > 0),
        PRIMARY KEY (document_id, order_line_id)
    ) STRICT;
    CREATE INDEX purchasing_bill_lines_by_order ON purchasing_bill_lines (order_line_id);

    CREATE TABLE purchasing_payments (
        id TEXT PRIMARY KEY NOT NULL,
        number TEXT NOT NULL UNIQUE,
        year INTEGER NOT NULL,
        sequence INTEGER NOT NULL CHECK (sequence > 0),
        status TEXT NOT NULL CHECK (status IN ('recorded', 'void')),
        deleted INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1) AND (deleted = 0 OR status = 'draft')),
        date TEXT NOT NULL,
        supplier_id TEXT NOT NULL,
        supplier_code TEXT NOT NULL,
        supplier_name TEXT NOT NULL,
        supplier_address TEXT NOT NULL,
        supplier_city TEXT NOT NULL,
        supplier_tax_id TEXT NOT NULL,
        supplier_terms_days INTEGER NOT NULL CHECK (supplier_terms_days BETWEEN 0 AND 365),
        notes TEXT NOT NULL,
        bill_id TEXT NOT NULL REFERENCES purchasing_bills(id),
        total_sen INTEGER NOT NULL CHECK (total_sen > 0),
        method TEXT NOT NULL CHECK (method IN ('cash', 'transfer', 'other')),
        reference TEXT NOT NULL
    ) STRICT;
    CREATE INDEX purchasing_payments_by_bill ON purchasing_payments (bill_id);
    CREATE UNIQUE INDEX purchasing_orders_by_sequence ON purchasing_orders (year, sequence);
    CREATE INDEX purchasing_orders_by_supplier ON purchasing_orders (supplier_id) WHERE deleted = 0;
    CREATE UNIQUE INDEX purchasing_receipts_by_sequence ON purchasing_receipts (year, sequence);
    CREATE INDEX purchasing_receipts_by_supplier ON purchasing_receipts (supplier_id) WHERE deleted = 0;
    CREATE UNIQUE INDEX purchasing_bills_by_sequence ON purchasing_bills (year, sequence);
    CREATE INDEX purchasing_bills_by_supplier ON purchasing_bills (supplier_id) WHERE deleted = 0;
    CREATE UNIQUE INDEX purchasing_payments_by_sequence ON purchasing_payments (year, sequence);
    CREATE INDEX purchasing_payments_by_supplier ON purchasing_payments (supplier_id) WHERE deleted = 0;",
)];
