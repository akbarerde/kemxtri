INSERT INTO accounts.users (id, email, name, verified, kind, role) VALUES
    ('owner-fixture', 'owner@fixture.invalid', 'Owner', true, 'organizer', NULL),
    ('gate-fixture', 'gate@fixture.invalid', 'Gate', true, 'organizerStaff', NULL),
    ('legacy-fixture', 'legacy@fixture.invalid', 'Legacy', true, 'internal', 'owner');

INSERT INTO organizers.organizers (id) VALUES
    ('a1000000-0000-4000-8000-000000000001'), ('b2000000-0000-4000-8000-000000000001');

INSERT INTO organizers.memberships (id, organizer_id, user_id)
SELECT seed.id::uuid, seed.organizer_id::uuid, refs.id
FROM (VALUES
    ('a1000000-0000-4000-8000-000000000002', 'a1000000-0000-4000-8000-000000000001', 'owner-fixture'),
    ('b2000000-0000-4000-8000-000000000002', 'b2000000-0000-4000-8000-000000000001', 'owner-fixture'),
    ('a1000000-0000-4000-8000-000000000003', 'a1000000-0000-4000-8000-000000000001', 'gate-fixture')
) seed(id, organizer_id, account_id)
JOIN identity.user_refs refs ON refs.legacy_user_id = seed.account_id;

INSERT INTO activities.activities (id, organizer_id) VALUES
    ('a1000000-0000-4000-8000-000000000004', 'a1000000-0000-4000-8000-000000000001'),
    ('a1000000-0000-4000-8000-000000000005', 'a1000000-0000-4000-8000-000000000001'),
    ('b2000000-0000-4000-8000-000000000004', 'b2000000-0000-4000-8000-000000000001');

INSERT INTO organizers.membership_permissions (membership_id, permission) VALUES
    ('a1000000-0000-4000-8000-000000000002', 'activities.create'),
    ('a1000000-0000-4000-8000-000000000002', 'activities.publish'),
    ('a1000000-0000-4000-8000-000000000002', 'organizers.bank.change'),
    ('a1000000-0000-4000-8000-000000000002', 'payments.payouts.request'),
    ('b2000000-0000-4000-8000-000000000002', 'activities.create'),
    ('b2000000-0000-4000-8000-000000000002', 'activities.publish.preview'),
    ('a1000000-0000-4000-8000-000000000003', 'access.gates.scan');

INSERT INTO organizers.assignments (id, organizer_id, activity_id, membership_id, scope, point_ref) VALUES
    ('a1000000-0000-4000-8000-000000000006', 'a1000000-0000-4000-8000-000000000001',
     'a1000000-0000-4000-8000-000000000004', 'a1000000-0000-4000-8000-000000000003', 'gate', 'gate-a'),
    ('a1000000-0000-4000-8000-000000000007', 'a1000000-0000-4000-8000-000000000001',
     'a1000000-0000-4000-8000-000000000004', 'a1000000-0000-4000-8000-000000000003', 'counter', 'gate-a');

INSERT INTO organizers.assignment_permissions (assignment_id, permission) VALUES
    ('a1000000-0000-4000-8000-000000000006', 'access.gates.scan'),
    ('a1000000-0000-4000-8000-000000000007', 'access.gates.scan');
