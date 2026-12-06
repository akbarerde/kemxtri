-- Run after the baseline Hub migrations in an isolated, empty test database.
-- Provision any needed login in the test environment. This seed carries no credentials.
BEGIN;

INSERT INTO accounts.users (id, email, name, verified, disabled, kind, role, google_subject)
VALUES
    ('10100000-0000-4000-8000-000000000001', 'f01-owner@example.invalid',
        'Fixture Console Owner', true, false, 'internal', 'owner', NULL),
    ('10100000-0000-4000-8000-000000000002', 'f01-organizer@example.invalid',
        'Fixture Organizer', true, false, 'organizer', NULL, 'f01-test-google-subject'),
    ('10100000-0000-4000-8000-000000000003', 'f01-disabled@example.invalid',
        'Fixture Disabled Organizer', true, true, 'organizer', NULL, NULL);

INSERT INTO inventory.items
    (id, name, name_key, category, category_key, created_at_ms, updated_at_ms,
     uom, code, code_key, changed_by, changed_at_ms)
VALUES
    ('10100000-0000-4000-8000-000000000004', 'F01 Fixture Paper', 'f01 fixture paper',
     'Material', 'material', 1780275600000, 1780275600000, 'sheet', 'F01-PAPER', 'f01-paper',
     '10100000-0000-4000-8000-000000000001', 1780275600000);

INSERT INTO inventory.stock_movements
    (item_id, item_code, item_name, item_category, kind, qty_milli, balance_after_milli,
     unit_cost_sen, value_sen, value_after_sen, reference, note, recorded_at_ms, changed_by, changed_at_ms)
VALUES
    ('10100000-0000-4000-8000-000000000004', 'F01-PAPER', 'F01 Fixture Paper', 'Material',
     'in', 12000, 12000, 250000, 3000000, 3000000, 'F01-STOCK', '', 1780275600000,
     '10100000-0000-4000-8000-000000000001', 1780275600000);

COMMIT;
