-- Minimal legacy schema for executing the original F01-03 migration and projections.
CREATE SCHEMA accounts;
CREATE SCHEMA organizer;
CREATE SCHEMA partners;
CREATE SCHEMA studio;
CREATE SCHEMA sales;
CREATE SCHEMA finance;
CREATE SCHEMA purchasing;
CREATE SCHEMA system;

CREATE TABLE accounts.users (id text PRIMARY KEY, kind text, verified boolean, disabled boolean);
CREATE TABLE organizer.profiles (user_id text PRIMARY KEY, version bigint, updated_at_ms bigint);
CREATE TABLE organizer.price_tables (version integer PRIMARY KEY, json jsonb, saved_at_ms bigint,
                                     revision bigint, state text);
CREATE TABLE partners.partners (id text PRIMARY KEY);
CREATE TABLE sales.orders (id text PRIMARY KEY);
CREATE TABLE studio.projects (id text PRIMARY KEY, sales_order_id text, customer_id text);
CREATE TABLE studio.wristbands (id text PRIMARY KEY, project_id text);
CREATE TABLE finance.entry_lines (id text PRIMARY KEY);
CREATE TABLE sales.payments (id text PRIMARY KEY);
CREATE TABLE purchasing.payments (id text PRIMARY KEY);
CREATE TABLE sales.deliveries (id text PRIMARY KEY);

-- Studio registry as of migrations 5–7, including the original global key and audit reference.
CREATE TABLE studio.issued_codes (
    code text PRIMARY KEY,
    wristband_id text NOT NULL,
    project_id text NOT NULL,
    source text NOT NULL CHECK (source IN ('generated', 'imported', 'manual')),
    status text NOT NULL CHECK (status IN ('active', 'retired')),
    issued_at_ms bigint NOT NULL,
    retired_at_ms bigint,
    changed_by text NOT NULL DEFAULT 'legacy',
    audit_ref uuid NOT NULL DEFAULT gen_random_uuid() UNIQUE
);
CREATE INDEX studio_issued_codes_by_wristband ON studio.issued_codes (wristband_id, status);

-- Marker for the invoice write in the same transaction as the reservation under test.
CREATE TABLE system.f03_03_fixture_invoices (
    organizer_id uuid NOT NULL,
    checkout_id uuid NOT NULL,
    PRIMARY KEY (organizer_id, checkout_id)
);
