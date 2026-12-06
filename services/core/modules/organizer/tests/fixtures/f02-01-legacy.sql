-- Load into an empty database with the Hub accounts schema and organizer migrations 1–2.
INSERT INTO accounts.users (id, email, name, verified, disabled, kind, role) VALUES
    ('a2100000-0000-4000-8000-000000000001', 'alpha@example.invalid', 'Fixture Organizer', true, false, 'organizer', NULL),
    ('legacy-beta', 'beta@example.invalid', 'Fixture Organizer', true, false, 'organizer', 'owner'),
    ('legacy-staff', 'staff@example.invalid', 'Fixture Staff', true, false, 'organizerStaff', 'staff'),
    ('legacy-pending', 'pending@example.invalid', 'Fixture Pending', false, false, 'organizer', NULL),
    ('legacy-disabled', 'disabled@example.invalid', 'Fixture Disabled', true, true, 'organizer', NULL),
    ('legacy-first-visit', 'first-visit@example.invalid', 'Fixture First Visit', true, false, 'organizer', NULL),
    ('legacy-buyer', 'buyer@example.invalid', 'Fixture Buyer', true, false, 'attendee', NULL),
    ('legacy-reviewer', 'reviewer@example.invalid', 'Fixture Reviewer', true, false, 'internal', 'owner');

INSERT INTO organizer.profiles (
    user_id, name, contact_person, phone, address, city, postal_code, tax_id, language,
    updated_at_ms, version, changed_by, changed_at_ms
) VALUES
    ('a2100000-0000-4000-8000-000000000001', 'Fixture Organizer', 'Fixture A', 'SYNTH-PHONE-A',
        'Fixture Address A', 'Fixture City', '00001', 'SYNTH-TAX-A', 'en', 1796342400000, 7,
        'a2100000-0000-4000-8000-000000000001', 1796342400000),
    ('legacy-beta', 'Fixture Organizer', 'Fixture B', 'SYNTH-PHONE-B', 'Fixture Address B',
        'Fixture City', '00002', 'SYNTH-TAX-B', 'id', 1796342400000, 4, 'legacy-beta', 1796342400000),
    ('legacy-staff', 'Fixture Staff', '', '', '', '', '', '', 'id',
        1796342400000, 1, 'legacy-staff', 1796342400000),
    ('legacy-pending', 'Fixture Pending', '', '', '', '', '', '', 'id',
        1796342400000, 1, 'legacy-pending', 1796342400000),
    ('legacy-disabled', 'Fixture Disabled', '', '', '', '', '', '', 'id',
        1796342400000, 1, 'legacy-disabled', 1796342400000);

-- Synthetic input for a future import test. Hub has no legacy decision table.
CREATE TEMP TABLE f02_01_decision_fixture AS
SELECT * FROM (VALUES
    ('a2100000-0000-4000-8000-000000000001', 'ref-a-1', 1, 'revision_required', 'legacy-reviewer',
        1796342401000::bigint, 'Fixture corrections'),
    ('a2100000-0000-4000-8000-000000000001', 'ref-a-2', 2, 'approved', 'legacy-reviewer',
        1796342402000, 'Fixture evidence checked'),
    ('legacy-beta', 'ref-b-1', 1, 'approved', 'legacy-reviewer', 1796342403000, 'Fixture record one'),
    ('legacy-beta', 'ref-b-2', 1, 'rejected', 'legacy-reviewer', 1796342404000, 'Fixture record two')
) AS decisions (legacy_user_id, source_ref, review_round, outcome, reviewer_id, decided_at_ms, reason);

DO $assert$
BEGIN
    IF (SELECT count(*) FROM accounts.users) <> 8
        OR (SELECT count(*) FROM organizer.profiles) <> 5
        OR (SELECT array_agg(p.user_id ORDER BY p.user_id)
            FROM organizer.profiles p
            JOIN accounts.users u ON u.id = p.user_id
            WHERE u.verified AND NOT u.disabled AND u.kind = 'organizer'
                AND (u.role IS NULL OR u.role = 'owner'))
            IS DISTINCT FROM ARRAY['a2100000-0000-4000-8000-000000000001', 'legacy-beta']
        OR (SELECT count(DISTINCT p.name) FROM organizer.profiles p
            WHERE p.user_id IN ('a2100000-0000-4000-8000-000000000001', 'legacy-beta')) <> 1
        OR NOT EXISTS (
            SELECT 1 FROM accounts.users u
            WHERE u.id = 'legacy-first-visit' AND u.verified AND NOT u.disabled
                AND u.kind = 'organizer' AND u.role IS NULL
                AND NOT EXISTS (SELECT 1 FROM organizer.profiles p WHERE p.user_id = u.id)
        )
    THEN
        RAISE EXCEPTION 'Unexpected legacy account/profile fixture';
    END IF;

    IF (SELECT array_agg(outcome ORDER BY review_round) FROM f02_01_decision_fixture
        WHERE legacy_user_id = 'a2100000-0000-4000-8000-000000000001')
        IS DISTINCT FROM ARRAY['revision_required', 'approved']
        OR (SELECT count(DISTINCT outcome) = 2 AND count(DISTINCT review_round) = 1
            FROM f02_01_decision_fixture WHERE legacy_user_id = 'legacy-beta') IS DISTINCT FROM true
    THEN
        RAISE EXCEPTION 'Unexpected legacy decision fixture';
    END IF;
END
$assert$;

SELECT 'f02-01 fixture OK (accounts=8, profiles=5, owner candidates=2, eligible first visits=1, decision rows=4)' AS evidence;
