-- Final shape of Console's SQLite schema, with audit columns and a version
-- on every document (drafts are edited by several people).

CREATE TABLE sales.quotations (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'sent', 'accepted', 'rejected')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp BIGINT CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms BIGINT NOT NULL,
    updated_at_ms BIGINT NOT NULL,
    valid_until TEXT NOT NULL,
    subtotal_sen BIGINT NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen BIGINT NOT NULL CHECK (tax_sen >= 0),
    total_sen BIGINT NOT NULL CHECK (total_sen = subtotal_sen + tax_sen),
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL
);
CREATE INDEX sales_quotations_customer ON sales.quotations(customer_id);

CREATE TABLE sales.quotation_lines (
    id TEXT PRIMARY KEY,
    doc_id TEXT NOT NULL REFERENCES sales.quotations(id) ON DELETE CASCADE,
    position BIGINT NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity BIGINT NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen BIGINT NOT NULL CHECK (price_sen >= 0),
    discount_bp BIGINT NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen BIGINT NOT NULL CHECK (amount_sen >= 0),
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    UNIQUE (doc_id, position)
);

CREATE TABLE sales.orders (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'confirmed', 'closed', 'cancelled')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp BIGINT CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms BIGINT NOT NULL,
    updated_at_ms BIGINT NOT NULL,
    quotation_id TEXT UNIQUE REFERENCES sales.quotations(id),
    -- A snapshot: the project may later leave the studio directory.
    project_id TEXT,
    project_name TEXT,
    subtotal_sen BIGINT NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen BIGINT NOT NULL CHECK (tax_sen >= 0),
    total_sen BIGINT NOT NULL CHECK (total_sen = subtotal_sen + tax_sen),
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    CHECK ((project_id IS NULL) = (project_name IS NULL))
);
CREATE INDEX sales_orders_customer ON sales.orders(customer_id);

CREATE TABLE sales.order_lines (
    id TEXT PRIMARY KEY,
    doc_id TEXT NOT NULL REFERENCES sales.orders(id) ON DELETE CASCADE,
    position BIGINT NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity BIGINT NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen BIGINT NOT NULL CHECK (price_sen >= 0),
    discount_bp BIGINT NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen BIGINT NOT NULL CHECK (amount_sen >= 0),
    wristband_id TEXT,
    wristband_name TEXT,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    CHECK ((wristband_id IS NULL) = (wristband_name IS NULL)),
    UNIQUE (doc_id, position)
);

CREATE TABLE sales.deliveries (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'delivered', 'void')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp BIGINT CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms BIGINT NOT NULL,
    updated_at_ms BIGINT NOT NULL,
    order_id TEXT NOT NULL REFERENCES sales.orders(id),
    subtotal_sen BIGINT NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen BIGINT NOT NULL CHECK (tax_sen >= 0),
    total_sen BIGINT NOT NULL CHECK (total_sen = subtotal_sen + tax_sen),
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL
);
CREATE INDEX sales_deliveries_customer ON sales.deliveries(customer_id);
CREATE INDEX sales_deliveries_order ON sales.deliveries(order_id);

CREATE TABLE sales.delivery_lines (
    id TEXT PRIMARY KEY,
    doc_id TEXT NOT NULL REFERENCES sales.deliveries(id) ON DELETE CASCADE,
    position BIGINT NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity BIGINT NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen BIGINT NOT NULL CHECK (price_sen >= 0),
    discount_bp BIGINT NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen BIGINT NOT NULL CHECK (amount_sen >= 0),
    order_line_id TEXT NOT NULL REFERENCES sales.order_lines(id),
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    UNIQUE (doc_id, order_line_id),
    UNIQUE (doc_id, position)
);

CREATE TABLE sales.invoices (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'issued', 'void')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp BIGINT CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms BIGINT NOT NULL,
    updated_at_ms BIGINT NOT NULL,
    order_id TEXT NOT NULL REFERENCES sales.orders(id),
    due_date TEXT NOT NULL,
    subtotal_sen BIGINT NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen BIGINT NOT NULL CHECK (tax_sen >= 0),
    total_sen BIGINT NOT NULL CHECK (total_sen = subtotal_sen + tax_sen),
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL
);
CREATE INDEX sales_invoices_customer ON sales.invoices(customer_id);
CREATE INDEX sales_invoices_order ON sales.invoices(order_id);

CREATE TABLE sales.invoice_lines (
    id TEXT PRIMARY KEY,
    doc_id TEXT NOT NULL REFERENCES sales.invoices(id) ON DELETE CASCADE,
    position BIGINT NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity BIGINT NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen BIGINT NOT NULL CHECK (price_sen >= 0),
    discount_bp BIGINT NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen BIGINT NOT NULL CHECK (amount_sen >= 0),
    order_line_id TEXT NOT NULL REFERENCES sales.order_lines(id),
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    UNIQUE (doc_id, order_line_id),
    UNIQUE (doc_id, position)
);

CREATE TABLE sales.payments (
    id TEXT PRIMARY KEY,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('recorded', 'void')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp BIGINT CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms BIGINT NOT NULL,
    updated_at_ms BIGINT NOT NULL,
    invoice_id TEXT NOT NULL REFERENCES sales.invoices(id),
    amount_sen BIGINT NOT NULL CHECK (amount_sen > 0),
    method TEXT NOT NULL CHECK (method IN ('cash', 'transfer', 'other')),
    reference TEXT NOT NULL CHECK (length(reference) <= 60),
    version BIGINT NOT NULL DEFAULT 1,
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL
);
CREATE INDEX sales_payments_customer ON sales.payments(customer_id);
CREATE INDEX sales_payments_invoice ON sales.payments(invoice_id, status);

CREATE TABLE sales.company (
    id BIGINT PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    tax_id TEXT NOT NULL DEFAULT '',
    bank_details TEXT NOT NULL DEFAULT '',
    invoice_footer TEXT NOT NULL DEFAULT '',
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL
);
INSERT INTO sales.company (id, changed_by, changed_at_ms) VALUES (1, 'system', 0);

-- Keep the last assigned number even when its draft is deleted. A number is
-- taken by updating this row, so concurrent documents of one series queue on
-- its row lock and never share a number.
CREATE TABLE sales.number_sequences (
    prefix TEXT NOT NULL CHECK (prefix IN ('QUO', 'SO', 'DO', 'INV', 'RCV')),
    year BIGINT NOT NULL CHECK (year BETWEEN 1 AND 9999),
    sequence BIGINT NOT NULL CHECK (sequence > 0),
    changed_by TEXT NOT NULL,
    changed_at_ms BIGINT NOT NULL,
    PRIMARY KEY (prefix, year)
);
