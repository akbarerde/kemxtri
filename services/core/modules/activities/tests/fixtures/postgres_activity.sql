SET LOCAL TIME ZONE 'UTC';

DO $$
DECLARE
    personal constant uuid := '00000000-0000-0000-0000-000000000001';
    organization constant uuid := '00000000-0000-0000-0000-000000000002';
    anchor constant uuid := '00000000-0000-0000-0000-000000000003';
    public_id constant uuid := '00000000-0000-0000-0000-000000000004';
    profile constant uuid := '00000000-0000-0000-0000-000000000005';
    new_draft record;
    fetched record;
    changed bigint;
BEGIN
    EXECUTE format('EXECUTE get_draft(%L, %L)', personal, anchor) INTO fetched;
    IF fetched.id IS NOT NULL OR NOT EXISTS (
        SELECT FROM activities.activities WHERE id = anchor AND organizer_id = personal
    ) THEN
        RAISE EXCEPTION 'migration changed the legacy anchor or exposed it as a draft';
    END IF;

    EXECUTE format('EXECUTE create_draft(%L, %L, %L, %L, %L, %L, NULL, %L, %L, %L)',
        organization, 'Private fixture', 'Draft details', 'Jakarta', 'Hall A', profile,
        '2027-01-01T17:30:00Z', '2027-01-01T19:00:00Z', 'Asia/Jakarta') INTO new_draft;
    EXECUTE format('EXECUTE get_draft(%L, %L)', organization, new_draft.id) INTO fetched;
    IF fetched.revision IS DISTINCT FROM 1 OR fetched.status IS DISTINCT FROM 'DRAFT'
        OR fetched.visibility IS DISTINCT FROM 'PRIVATE' OR fetched.profile_media_id IS DISTINCT FROM profile
        OR fetched.time_zone IS DISTINCT FROM 'Asia/Jakarta'
        OR fetched.scheduled_start_at IS DISTINCT FROM '2027-01-01T17:30:00Z'::timestamptz
        OR fetched.scheduled_end_at IS DISTINCT FROM '2027-01-01T19:00:00Z'::timestamptz THEN
        RAISE EXCEPTION 'private draft did not round-trip';
    END IF;

    EXECUTE format('EXECUTE get_draft(%L, %L)', personal, new_draft.id) INTO fetched;
    IF fetched.id IS NOT NULL THEN RAISE EXCEPTION 'foreign tenant read a draft'; END IF;
    EXECUTE format('EXECUTE get_candidate(%L)', new_draft.id) INTO fetched;
    IF fetched.id IS NOT NULL THEN RAISE EXCEPTION 'private draft entered public lookup'; END IF;

    EXECUTE format('EXECUTE update_draft(%L, %L, 1, %L, %L, %L, %L, NULL, NULL, NULL, NULL, NULL)',
        personal, new_draft.id, 'Foreign edit', '', '', '') INTO changed;
    IF changed IS NOT NULL THEN RAISE EXCEPTION 'foreign tenant updated a draft'; END IF;
    EXECUTE format('EXECUTE update_draft(%L, %L, 1, %L, %L, %L, %L, NULL, NULL, NULL, NULL, NULL)',
        organization, new_draft.id, 'Private edit', '', '', '') INTO changed;
    IF changed IS DISTINCT FROM 2 THEN RAISE EXCEPTION 'draft revision did not advance'; END IF;
    EXECUTE format('EXECUTE update_draft(%L, %L, 1, %L, %L, %L, %L, NULL, NULL, NULL, NULL, NULL)',
        organization, new_draft.id, 'Stale edit', '', '', '') INTO changed;
    IF changed IS NOT NULL THEN RAISE EXCEPTION 'stale edit was accepted'; END IF;
    EXECUTE format('EXECUTE get_draft(%L, %L)', organization, new_draft.id) INTO fetched;
    IF fetched.name IS DISTINCT FROM 'Private edit' OR fetched.revision IS DISTINCT FROM 2 THEN
        RAISE EXCEPTION 'rejected edit changed stored data';
    END IF;

    BEGIN
        EXECUTE format('EXECUTE create_draft(%L, NULL, %L, %L, %L, NULL, NULL, NULL, NULL, NULL)',
            organization, '', '', '');
        RAISE EXCEPTION 'missing draft name was accepted';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
    BEGIN
        UPDATE activities.activities SET visibility = 'PUBLIC' WHERE id = new_draft.id;
        RAISE EXCEPTION 'public draft was accepted';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
    BEGIN
        UPDATE activities.activities SET scheduled_end_at = now() WHERE id = new_draft.id;
        RAISE EXCEPTION 'end time without start was accepted';
    EXCEPTION WHEN check_violation THEN NULL;
    END;

    -- Only the fixture seeds published rows. There is no publication statement in this slice.
    INSERT INTO activities.activities (id, organizer_id, name, description, location, venue,
        status, visibility, profile_media_id, scheduled_start_at, scheduled_end_at, time_zone)
    VALUES (public_id, personal, 'Public fixture', 'Public details', 'Jakarta', 'Hall B',
        'PUBLISHED', 'PRIVATE', profile, NULL, NULL, 'Asia/Jakarta');
    EXECUTE format('EXECUTE get_candidate(%L)', public_id) INTO fetched;
    IF fetched.id IS NOT NULL THEN RAISE EXCEPTION 'private publication entered lookup'; END IF;
    UPDATE activities.activities SET visibility = 'PUBLIC' WHERE id = public_id;
    EXECUTE format('EXECUTE get_candidate(%L)', public_id) INTO fetched;
    IF fetched.id IS NOT NULL THEN RAISE EXCEPTION 'unscheduled publication entered lookup'; END IF;
    UPDATE activities.activities SET scheduled_start_at = '2027-01-01T17:30:00Z',
        scheduled_end_at = '2027-01-01T19:00:00Z', status = 'CANCELLED' WHERE id = public_id;
    EXECUTE format('EXECUTE get_candidate(%L)', public_id) INTO fetched;
    IF fetched.id IS NOT NULL THEN RAISE EXCEPTION 'cancelled Activity entered lookup'; END IF;
    UPDATE activities.activities SET status = 'PUBLISHED' WHERE id = public_id;
    EXECUTE format('EXECUTE update_draft(%L, %L, 1, %L, %L, %L, %L, NULL, NULL, NULL, NULL, NULL)',
        personal, public_id, 'Published edit', '', '', '') INTO changed;
    IF changed IS NOT NULL THEN RAISE EXCEPTION 'draft edit changed a published Activity'; END IF;
END;
$$;

EXECUTE get_candidate('00000000-0000-0000-0000-000000000004');
