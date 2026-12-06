-- Run after loading legacy-hub.sql and applying the Core hub_data migration.
BEGIN;

DO $fixture$
DECLARE
    org_a CONSTANT uuid := '10100000-0000-4000-8000-000000000020';
    org_b CONSTANT uuid := '10100000-0000-4000-8000-000000000021';
    activity_a CONSTANT uuid := '10100000-0000-4000-8000-000000000022';
    activity_b CONSTANT uuid := '10100000-0000-4000-8000-000000000023';
    member_a CONSTANT uuid := '10100000-0000-4000-8000-000000000024';
    member_b CONSTANT uuid := '10100000-0000-4000-8000-000000000025';
    user_a CONSTANT uuid := '10100000-0000-4000-8000-000000000002';
    user_b CONSTANT uuid := '10100000-0000-4000-8000-000000000001';
BEGIN
    INSERT INTO organizers.organizers (id) VALUES (org_a), (org_b);
    INSERT INTO activities.activities (organizer_id, id)
    VALUES (org_a, activity_a), (org_b, activity_b);
    INSERT INTO organizers.memberships (organizer_id, id, user_id)
    VALUES (org_a, member_a, user_a), (org_b, member_b, user_b);
    INSERT INTO organizers.assignments (organizer_id, activity_id, membership_id, scope, point_ref)
    VALUES (org_a, activity_a, member_a, 'exchange', 'exchange-a'),
           (org_b, activity_b, member_b, 'exchange', 'exchange-b');

    BEGIN
        INSERT INTO organizers.assignments (organizer_id, activity_id, membership_id, scope, point_ref)
        VALUES (org_a, activity_b, member_a, 'exchange', 'exchange-b');
        RAISE EXCEPTION 'Assignment accepted an Activity from another tenant';
    EXCEPTION WHEN foreign_key_violation THEN
        NULL;
    END;

    BEGIN
        INSERT INTO organizers.assignments (organizer_id, activity_id, membership_id, scope, point_ref)
        VALUES (org_b, activity_b, member_a, 'exchange', 'exchange-b');
        RAISE EXCEPTION 'Assignment accepted a membership from another tenant';
    EXCEPTION WHEN foreign_key_violation THEN
        NULL;
    END;

    IF (SELECT count(*) FROM organizers.assignments WHERE organizer_id IN (org_a, org_b)) <> 2 THEN
        RAISE EXCEPTION 'Fixture must retain exactly the two same-tenant assignments';
    END IF;
END;
$fixture$;

ROLLBACK;
