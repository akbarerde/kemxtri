-- F03-03: reserve QR UID capacity before a checkout is billed.
--
-- A space is a prefix (0-4 ASCII letters or digits, stored in capitals) plus a
-- fixed number of digits (1-10). Spaces overlap whenever one's full codes can
-- equal another's (`A1` + `001` and `A` + `1001` both produce `A1001`), so every
-- reservation is checked against every code in use: Studio's registry in all
-- statuses, printed codes found outside the registry, and earlier claims. Code
-- text is compared exactly; legacy codes keep the text that was printed.
--
-- Fail closed: no reservation succeeds until the legacy history is recorded as
-- complete for the registry's current generation (record_uid_legacy_coverage).

CREATE TABLE wristbands.uid_legacy_coverage (
    singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
    evidence_ref text NOT NULL CHECK (btrim(evidence_ref) <> ''),
    registry_generation bigint NOT NULL CHECK (registry_generation >= 0),
    recorded_at timestamptz NOT NULL DEFAULT clock_timestamp()
);

-- Codes printed by Studio that never reached studio.issued_codes (unsynchronized
-- prints, retired local history, print artifacts), exactly as printed.
CREATE TABLE wristbands.uid_legacy_print_codes (
    code text COLLATE "C" PRIMARY KEY CHECK (code <> '')
);

CREATE TABLE wristbands.uid_capacity_reservations (
    organizer_id uuid NOT NULL REFERENCES organizers.organizers(id),
    checkout_id uuid NOT NULL,
    request jsonb NOT NULL,
    expires_at timestamptz NOT NULL,
    released_at timestamptz,
    PRIMARY KEY (organizer_id, checkout_id)
);

-- One row per reserved code. The primary key makes a full code belong to one
-- unit across items, batches, organizers and activities.
CREATE TABLE wristbands.uid_capacity_claims (
    code text COLLATE "C" PRIMARY KEY,
    organizer_id uuid NOT NULL,
    checkout_id uuid NOT NULL,
    item_id uuid NOT NULL,
    FOREIGN KEY (organizer_id, checkout_id)
        REFERENCES wristbands.uid_capacity_reservations (organizer_id, checkout_id)
);

CREATE INDEX uid_capacity_claims_by_checkout
    ON wristbands.uid_capacity_claims (organizer_id, checkout_id);

-- Records that the legacy history is complete for the registry as it is now and
-- adds printed codes found outside it. Run it after the field inventory.
CREATE FUNCTION wristbands.record_uid_legacy_coverage(p_evidence_ref text, p_print_codes text[])
RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog SET lock_timeout = '10s' AS $$
BEGIN
    IF p_evidence_ref IS NULL OR btrim(p_evidence_ref) = '' OR p_print_codes IS NULL
       OR array_position(p_print_codes, NULL) IS NOT NULL OR array_position(p_print_codes, '') IS NOT NULL THEN
        RAISE EXCEPTION 'Invalid UID coverage record' USING ERRCODE = '22023';
    END IF;
    LOCK TABLE wristbands.uid_capacity_reservations IN SHARE ROW EXCLUSIVE MODE;
    LOCK TABLE studio.issued_codes IN SHARE MODE;
    INSERT INTO wristbands.uid_legacy_print_codes (code)
    SELECT DISTINCT code FROM unnest(p_print_codes) AS code ON CONFLICT DO NOTHING;
    INSERT INTO wristbands.uid_legacy_coverage (evidence_ref, registry_generation)
    VALUES (p_evidence_ref, coalesce((
        SELECT generation FROM audit.target_generations WHERE target_type = 'studio.issued_codes'
    ), 0))
    ON CONFLICT (singleton) DO UPDATE SET evidence_ref = EXCLUDED.evidence_ref,
        registry_generation = EXCLUDED.registry_generation, recorded_at = clock_timestamp();
END;
$$;

-- Reserves every requested space in one transaction, or none of them. A lock held
-- longer than 10 seconds by another transaction fails with SQLSTATE 55P03 instead
-- of queueing every checkout behind it. The caller
-- must run it on the checkout's own transaction, before creating the invoice, so
-- a failure rolls back the whole checkout. Retrying the same checkout with the same
-- request and expiry returns the saved reservation.
CREATE FUNCTION wristbands.reserve_uid_capacity(
    p_organizer uuid, p_checkout uuid, p_items jsonb, p_expires_at timestamptz
) RETURNS void LANGUAGE plpgsql SET search_path = pg_catalog SET lock_timeout = '10s' AS $$
DECLARE
    item record;
    saved wristbands.uid_capacity_reservations%ROWTYPE;
    normalized jsonb;
    inserted bigint;
BEGIN
    IF p_organizer IS NULL OR p_checkout IS NULL OR p_expires_at IS NULL
       OR NOT isfinite(p_expires_at) OR jsonb_typeof(p_items) IS DISTINCT FROM 'array' THEN
        RAISE EXCEPTION 'Invalid UID reservation request' USING ERRCODE = '22023';
    END IF;

    WITH items AS (
        SELECT item_id, coalesce(prefix, '') COLLATE "C" AS prefix, digits, quantity
        FROM jsonb_to_recordset(p_items) AS i(item_id uuid, prefix text, digits integer, quantity integer)
    )
    SELECT jsonb_agg(jsonb_build_object('item_id', item_id, 'prefix', upper(prefix),
                                      'digits', digits, 'quantity', quantity) ORDER BY item_id)
      INTO normalized
      FROM items
    HAVING count(*) = count(DISTINCT item_id) AND count(*) > 0
       AND bool_and(prefix ~ '^[A-Za-z0-9]{0,4}$' AND digits IS NOT NULL
                    AND digits BETWEEN 1 AND 10 AND quantity IS NOT NULL
                    AND quantity BETWEEN 1 AND 1000000);

    IF normalized IS NULL THEN
        RAISE EXCEPTION 'Invalid UID reservation items' USING ERRCODE = '22023';
    END IF;
    IF current_setting('transaction_isolation') <> 'read committed' THEN
        RAISE EXCEPTION 'UID reservation requires read committed' USING ERRCODE = '55000';
    END IF;

    -- Every reservation takes the same lock because different formats can overlap.
    -- The registry lock keeps Studio from registering a code while the search runs;
    -- reject_reserved_uid protects the codes once the checkout has committed.
    LOCK TABLE wristbands.uid_capacity_reservations IN SHARE ROW EXCLUSIVE MODE;
    LOCK TABLE studio.issued_codes IN SHARE MODE;
    IF NOT EXISTS (
        SELECT FROM wristbands.uid_legacy_coverage
        WHERE registry_generation = coalesce((
            SELECT generation FROM audit.target_generations WHERE target_type = 'studio.issued_codes'
        ), 0)
        FOR SHARE
    ) THEN
        RAISE EXCEPTION 'Legacy UID coverage is unavailable' USING ERRCODE = '55000';
    END IF;

    SELECT * INTO saved FROM wristbands.uid_capacity_reservations
     WHERE organizer_id = p_organizer AND checkout_id = p_checkout;
    IF FOUND THEN
        IF saved.request IS DISTINCT FROM normalized OR saved.expires_at <> p_expires_at THEN
            RAISE EXCEPTION 'UID reservation retry differs from the original' USING ERRCODE = '22023';
        END IF;
        IF saved.released_at IS NOT NULL THEN
            RAISE EXCEPTION 'UID reservation was released' USING ERRCODE = '55000';
        END IF;
        RETURN;
    END IF;
    IF p_expires_at <= clock_timestamp() THEN
        RAISE EXCEPTION 'UID reservation must expire in the future' USING ERRCODE = '22023';
    END IF;

    INSERT INTO wristbands.uid_capacity_reservations (organizer_id, checkout_id, request, expires_at)
    VALUES (p_organizer, p_checkout, normalized, p_expires_at);

    -- Overlapping formats are nested. Fill the smaller spaces before their supersets.
    FOR item IN
        SELECT *, ('1' || repeat('0', digits))::bigint AS capacity,
                  prefix || repeat('0', digits) AS first_code,
                  prefix || repeat('9', digits) AS last_code
        FROM jsonb_to_recordset(normalized) AS i(item_id uuid, prefix text, digits integer, quantity integer)
        ORDER BY length(prefix) DESC, item_id
    LOOP
        WITH occupied_codes AS (
            SELECT upper(code COLLATE "C") AS code FROM wristbands.legacy_issued_codes
            UNION ALL SELECT upper(code) FROM wristbands.uid_legacy_print_codes
            UNION ALL SELECT code FROM wristbands.uid_capacity_claims
        ), occupied_values AS (
            SELECT DISTINCT right(code, item.digits)::bigint AS value
            FROM occupied_codes
            WHERE code BETWEEN item.first_code AND item.last_code
              AND left(code, length(item.prefix)) = item.prefix
              AND substring(code FROM length(item.prefix) + 1) ~ ('^[0-9]{' || item.digits || '}$')
            UNION ALL SELECT -1
            UNION ALL SELECT item.capacity
        ), gaps AS (
            SELECT value + 1 AS first_free, lead(value) OVER (ORDER BY value) - 1 AS last_free
            FROM occupied_values
        ), free AS (
            SELECT first_free, last_free, sum(last_free - first_free + 1) OVER () AS available,
                   coalesce(sum(last_free - first_free + 1) OVER (ORDER BY first_free
                       ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), 0) AS preceding
            FROM gaps WHERE first_free <= last_free
        )
        INSERT INTO wristbands.uid_capacity_claims (code, organizer_id, checkout_id, item_id)
        SELECT item.prefix || lpad(value::text, item.digits, '0'), p_organizer, p_checkout, item.item_id
        FROM free
        CROSS JOIN LATERAL generate_series(first_free,
            least(last_free, first_free + item.quantity - preceding::bigint - 1)) AS value
        WHERE available >= item.quantity AND preceding < item.quantity;

        GET DIAGNOSTICS inserted = ROW_COUNT;
        IF inserted <> item.quantity THEN
            RAISE EXCEPTION 'Insufficient UID capacity' USING ERRCODE = 'P0001';
        END IF;
    END LOOP;
END;
$$;

-- Releases a reservation whose deadline has passed. Call it only after resolving
-- any unsettled payment for this checkout; it returns whether it released one.
CREATE FUNCTION wristbands.release_expired_uid_capacity(p_organizer uuid, p_checkout uuid)
RETURNS boolean LANGUAGE plpgsql SET search_path = pg_catalog SET lock_timeout = '10s' AS $$
BEGIN
    LOCK TABLE wristbands.uid_capacity_reservations IN SHARE ROW EXCLUSIVE MODE;
    UPDATE wristbands.uid_capacity_reservations SET released_at = clock_timestamp()
    WHERE organizer_id = p_organizer AND checkout_id = p_checkout
      AND released_at IS NULL AND expires_at <= clock_timestamp();
    IF NOT FOUND THEN
        RETURN false;
    END IF;
    DELETE FROM wristbands.uid_capacity_claims
    WHERE organizer_id = p_organizer AND checkout_id = p_checkout;
    RETURN true;
END;
$$;
