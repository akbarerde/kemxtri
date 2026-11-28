CREATE TABLE sales_quotations (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'sent', 'accepted', 'rejected')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp INTEGER CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    valid_until TEXT NOT NULL,
    subtotal_sen INTEGER NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen INTEGER NOT NULL CHECK (tax_sen >= 0),
    total_sen INTEGER NOT NULL CHECK (total_sen = subtotal_sen + tax_sen)
) STRICT;
CREATE INDEX sales_quotations_customer ON sales_quotations(customer_id);

CREATE TABLE sales_quotation_lines (
    id TEXT PRIMARY KEY NOT NULL,
    doc_id TEXT NOT NULL REFERENCES sales_quotations(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen INTEGER NOT NULL CHECK (price_sen >= 0),
    discount_bp INTEGER NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen INTEGER NOT NULL CHECK (amount_sen >= 0),
    UNIQUE (doc_id, position)
) STRICT;

CREATE TABLE sales_orders (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'confirmed', 'closed', 'cancelled')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp INTEGER CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    quotation_id TEXT UNIQUE REFERENCES sales_quotations(id),
    project_id TEXT,
    project_name TEXT,
    subtotal_sen INTEGER NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen INTEGER NOT NULL CHECK (tax_sen >= 0),
    total_sen INTEGER NOT NULL CHECK (total_sen = subtotal_sen + tax_sen),
    CHECK ((project_id IS NULL) = (project_name IS NULL))
) STRICT;
CREATE INDEX sales_orders_customer ON sales_orders(customer_id);

CREATE TABLE sales_order_lines (
    id TEXT PRIMARY KEY NOT NULL,
    doc_id TEXT NOT NULL REFERENCES sales_orders(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen INTEGER NOT NULL CHECK (price_sen >= 0),
    discount_bp INTEGER NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen INTEGER NOT NULL CHECK (amount_sen >= 0),
    wristband_id TEXT,
    wristband_name TEXT,
    CHECK ((wristband_id IS NULL) = (wristband_name IS NULL)),
    UNIQUE (doc_id, position)
) STRICT;

CREATE TABLE sales_deliveries (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'delivered', 'void')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp INTEGER CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    order_id TEXT NOT NULL REFERENCES sales_orders(id),
    subtotal_sen INTEGER NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen INTEGER NOT NULL CHECK (tax_sen >= 0),
    total_sen INTEGER NOT NULL CHECK (total_sen = subtotal_sen + tax_sen)
) STRICT;
CREATE INDEX sales_deliveries_customer ON sales_deliveries(customer_id);

CREATE INDEX sales_deliveries_order ON sales_deliveries(order_id);

CREATE TABLE sales_delivery_lines (
    id TEXT PRIMARY KEY NOT NULL,
    doc_id TEXT NOT NULL REFERENCES sales_deliveries(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen INTEGER NOT NULL CHECK (price_sen >= 0),
    discount_bp INTEGER NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen INTEGER NOT NULL CHECK (amount_sen >= 0),
    order_line_id TEXT NOT NULL REFERENCES sales_order_lines(id),
    UNIQUE (doc_id, order_line_id),
    UNIQUE (doc_id, position)
) STRICT;

CREATE TABLE sales_invoices (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('draft', 'issued', 'void')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp INTEGER CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    order_id TEXT NOT NULL REFERENCES sales_orders(id),
    due_date TEXT NOT NULL,
    subtotal_sen INTEGER NOT NULL CHECK (subtotal_sen >= 0),
    tax_sen INTEGER NOT NULL CHECK (tax_sen >= 0),
    total_sen INTEGER NOT NULL CHECK (total_sen = subtotal_sen + tax_sen)
) STRICT;
CREATE INDEX sales_invoices_customer ON sales_invoices(customer_id);

CREATE INDEX sales_invoices_order ON sales_invoices(order_id);

CREATE TABLE sales_invoice_lines (
    id TEXT PRIMARY KEY NOT NULL,
    doc_id TEXT NOT NULL REFERENCES sales_invoices(id) ON DELETE CASCADE,
    position INTEGER NOT NULL CHECK (position >= 0),
    description TEXT NOT NULL CHECK (length(description) BETWEEN 1 AND 160),
    quantity INTEGER NOT NULL CHECK (quantity BETWEEN 1 AND 1000000),
    price_sen INTEGER NOT NULL CHECK (price_sen >= 0),
    discount_bp INTEGER NOT NULL CHECK (discount_bp BETWEEN 0 AND 10000),
    amount_sen INTEGER NOT NULL CHECK (amount_sen >= 0),
    order_line_id TEXT NOT NULL REFERENCES sales_order_lines(id),
    UNIQUE (doc_id, order_line_id),
    UNIQUE (doc_id, position)
) STRICT;

CREATE TABLE sales_payments (
    id TEXT PRIMARY KEY NOT NULL,
    number TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL CHECK (status IN ('recorded', 'void')),
    date TEXT NOT NULL,
    customer_id TEXT NOT NULL,
    customer_code TEXT NOT NULL,
    customer_name TEXT NOT NULL,
    customer_address TEXT NOT NULL,
    customer_city TEXT NOT NULL,
    customer_tax_id TEXT NOT NULL,
    tax_rate_bp INTEGER CHECK (tax_rate_bp BETWEEN 0 AND 10000),
    notes TEXT NOT NULL CHECK (length(notes) <= 500),
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    invoice_id TEXT NOT NULL REFERENCES sales_invoices(id),
    amount_sen INTEGER NOT NULL CHECK (amount_sen > 0),
    method TEXT NOT NULL CHECK (method IN ('cash', 'transfer', 'other')),
    reference TEXT NOT NULL CHECK (length(reference) <= 60)
) STRICT;
CREATE INDEX sales_payments_customer ON sales_payments(customer_id);

CREATE INDEX sales_payments_invoice ON sales_payments(invoice_id, status);

CREATE TABLE sales_company (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL DEFAULT '',
    address TEXT NOT NULL DEFAULT '',
    phone TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    tax_id TEXT NOT NULL DEFAULT '',
    bank_details TEXT NOT NULL DEFAULT '',
    invoice_footer TEXT NOT NULL DEFAULT ''
) STRICT;
INSERT INTO sales_company (id) VALUES (1);

-- Keep the last assigned number even when its draft is deleted.
CREATE TABLE sales_number_sequences (
    prefix TEXT NOT NULL CHECK (prefix IN ('QUO', 'SO', 'DO', 'INV', 'RCV')),
    year INTEGER NOT NULL CHECK (year BETWEEN 1 AND 9999),
    sequence INTEGER NOT NULL CHECK (sequence > 0),
    PRIMARY KEY (prefix, year)
) STRICT;
