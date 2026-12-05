INSERT INTO accounts.users (id, email, name, verified, kind)
VALUES ('a1000000-0000-4000-8000-000000000001', 'a@example.invalid', 'Test A', true, 'organizer'),
       ('legacy-user-b', 'b@example.invalid', 'Test B', true, 'organizer');

INSERT INTO accounts.sessions (token_hash, user_id, expires_at)
VALUES ('synthetic-session-hash', 'legacy-user-b', '2027-01-01T00:00:00Z');

INSERT INTO organizer.profiles (user_id, name, updated_at_ms, changed_by, changed_at_ms)
SELECT id, name, 1764547200123, id, 1764547200123 FROM accounts.users;

INSERT INTO organizer.price_tables (version, json, state, saved_at_ms, changed_by, changed_at_ms)
VALUES (1, '{}', 'published', 1764547200123, 'import', 1764547200123),
       (2, '{}', 'draft', 1764547200123, 'import', 1764547200123);

INSERT INTO partners.partners (id, kind, code, code_key, name, name_key, contact_person,
    phone, email, address, city, tax_id, notes, created_at_ms, updated_at_ms, changed_by, changed_at_ms)
VALUES ('customer-a', 'customer', 'TEST-A', 'test-a', 'Customer A', 'customer a', '',
        '', '', '', '', '', '', 0, 0, 'import', 0);

INSERT INTO sales.orders (id, number, status, date, customer_id, customer_code, customer_name,
    customer_address, customer_city, customer_tax_id, notes, created_at_ms, updated_at_ms,
    project_id, project_name, subtotal_sen, tax_sen, total_sen, changed_by, changed_at_ms)
VALUES ('order-a', 'TEST-01', 'confirmed', '2025-12-01', 'customer-a', 'TEST-A', 'Customer A',
        '', '', '', '', 0, 0, 'project-a', 'Project A', 9007199254740993, 5, 9007199254740998, 'import', 0);

INSERT INTO studio.projects (id, name, customer_id, sales_order_id, updated_at_ms, changed_by, changed_at_ms)
VALUES ('project-a', 'Project A', 'customer-a', 'order-a', 0, 'import', 0),
       ('project-b', 'Project B', NULL, 'unknown-order', 0, 'import', 0);

INSERT INTO studio.wristbands (id, project_id, name, quantity, status, updated_at_ms, changed_by, changed_at_ms)
VALUES ('band-a', 'project-a', 'Band A', 10, 'exported', 0, 'import', 0);

INSERT INTO studio.bundles (project_id, version, sha256, size, created_by, created_at_ms)
VALUES ('project-a', 1, repeat('a', 64), 100, 'import', 0);

INSERT INTO studio.issued_codes (code, wristband_id, project_id, source, status, issued_at_ms, changed_by)
VALUES ('FIXTURE-CODE-1', 'band-a', 'project-a', 'imported', 'active', 0, 'import'),
       ('FIXTURE-CODE-2', 'missing-band', 'project-a', 'imported', 'active', 0, 'import'),
       ('FIXTURE-CODE-3', 'band-a', 'project-b', 'imported', 'active', 0, 'import'),
       ('FIXTURE-CODE-4', 'band-a', 'missing-project', 'imported', 'active', 0, 'import');

INSERT INTO finance.entries (id, number, date, memo, source, status, changed_by, changed_at_ms)
VALUES ('journal-a', 'TEST-01', '2025-12-01', 'Synthetic opening', 'manual', 'posted', 'import', 0);

INSERT INTO finance.entry_lines (entry_id, position, account_id, debit_sen, credit_sen, memo, changed_by, changed_at_ms)
SELECT 'journal-a', 0, id, 9007199254740993, 0, '', 'import', 0 FROM finance.accounts WHERE role = 'cash'
UNION ALL
SELECT 'journal-a', 1, id, 0, 9007199254740993, '', 'import', 0 FROM finance.accounts WHERE role = 'opening_balance';
INSERT INTO system.idempotency (key, user_id, command, status, body, created_at_ms)
VALUES ('f01-04-legacy-replay', 'legacy-user-b', 'add_inventory_item', 200,
        '{"id":"synthetic-cached-item","minStock":0}'::jsonb, 1764547200000);
