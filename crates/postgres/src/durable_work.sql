ALTER TABLE system.idempotency
    ADD COLUMN scope TEXT NOT NULL DEFAULT 'global' CHECK (scope <> ''),
    ADD COLUMN result_expired BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN replay_projects TEXT[],
    DROP CONSTRAINT idempotency_pkey,
    ADD PRIMARY KEY (user_id, key, scope);

CREATE INDEX idempotency_due ON system.idempotency (created_at_ms)
WHERE NOT result_expired;

CREATE INDEX idempotency_studio_operation ON system.idempotency (user_id, scope, lower(left(key, 40)))
WHERE left(key, 3) = 'ob-';

INSERT INTO system.settings (key, value)
VALUES ('durable_work.fingerprint_v1', replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', ''));

CREATE TABLE system.outbox_events (
    id UUID PRIMARY KEY,
    event_type TEXT NOT NULL CHECK (event_type <> ''),
    aggregate_id TEXT NOT NULL CHECK (aggregate_id <> ''),
    organizer_id UUID,
    correlation_id UUID NOT NULL,
    causation_id UUID,
    request_user_id TEXT,
    request_key TEXT,
    request_scope TEXT,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    data JSONB NOT NULL CHECK (jsonb_typeof(data) = 'object'),
    FOREIGN KEY (request_user_id, request_key, request_scope)
        REFERENCES system.idempotency (user_id, key, scope) MATCH FULL
);

CREATE INDEX outbox_request ON system.outbox_events (request_user_id, request_key, request_scope)
WHERE request_key IS NOT NULL;

CREATE TABLE system.inbox_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source TEXT NOT NULL CHECK (source <> ''),
    account_ref TEXT NOT NULL CHECK (account_ref <> ''),
    delivery_id TEXT NOT NULL CHECK (delivery_id <> ''),
    fingerprint BYTEA NOT NULL CHECK (octet_length(fingerprint) = 32),
    data JSONB NOT NULL CHECK (jsonb_typeof(data) = 'object'),
    received_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    conflict_at TIMESTAMPTZ,
    UNIQUE (source, account_ref, delivery_id)
);

CREATE TYPE system.job_state AS ENUM ('pending', 'leased', 'succeeded', 'failed');
CREATE TYPE system.job_failure AS ENUM ('transient', 'provider_outcome_unknown', 'rejected');
CREATE TYPE system.job_result AS ENUM ('succeeded', 'retry', 'failed');

CREATE TABLE system.jobs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    consumer TEXT NOT NULL CHECK (consumer <> ''),
    outbox_id UUID REFERENCES system.outbox_events(id),
    inbox_id UUID REFERENCES system.inbox_events(id),
    state system.job_state NOT NULL DEFAULT 'pending',
    available_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    attempts BIGINT NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    lease_token UUID,
    lease_until TIMESTAMPTZ,
    failure system.job_failure,
    provider_observation TEXT CHECK (provider_observation IN ('matched', 'mismatch', 'unavailable')),
    CHECK (num_nonnulls(outbox_id, inbox_id) = 1),
    CHECK ((state = 'leased' AND lease_token IS NOT NULL AND lease_until IS NOT NULL)
        OR (state <> 'leased' AND lease_token IS NULL AND lease_until IS NULL)),
    UNIQUE (consumer, outbox_id),
    UNIQUE (consumer, inbox_id)
);

CREATE INDEX jobs_pending ON system.jobs (consumer, available_at, id) WHERE state = 'pending';
CREATE INDEX jobs_expiring ON system.jobs (consumer, lease_until, id) WHERE state = 'leased';

-- Keep the claim as a tombstone after clearing an expired outcome. A legacy
-- retirement success already has a null body and can outlive the retry window.
CREATE FUNCTION system.expire_idempotency(p_cutoff_ms BIGINT) RETURNS VOID LANGUAGE sql AS $$
    UPDATE system.idempotency AS i SET body = 'null'::jsonb, result_expired = TRUE
    WHERE i.created_at_ms < p_cutoff_ms AND NOT i.result_expired AND i.status <> 0
      AND NOT (i.command IN ('codes_retire', 'studio_project_facts', 'studio_wristband_facts', 'studio_delete_facts')
               AND i.status = 200 AND i.body = 'null'::jsonb)
      AND NOT (i.command IN ('production_event', 'production_return')
               AND i.status BETWEEN 200 AND 299 AND left(i.key, 3) = 'ob-')
      AND NOT (i.command IN ('codes_register', 'codes_reserve_range')
               AND i.body ? 'rollbackRetirements')
      AND NOT EXISTS (
        SELECT FROM system.outbox_events AS e JOIN system.jobs AS j ON j.outbox_id = e.id
        WHERE e.request_user_id = i.user_id AND e.request_key = i.key AND e.request_scope = i.scope
          AND j.state <> 'succeeded'
      );
$$;

CREATE TABLE system.refresh_topics (
    topic TEXT PRIMARY KEY,
    revision BIGINT NOT NULL CHECK (revision > 0)
);

CREATE TABLE system.job_replays (
    job_id UUID NOT NULL REFERENCES system.jobs(id),
    actor_id TEXT NOT NULL,
    reason TEXT NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 200),
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp()
);

CREATE TABLE system.studio_retirements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id TEXT NOT NULL,
    operation_id UUID NOT NULL,
    wristband_id TEXT NOT NULL,
    intent_fingerprint BYTEA NOT NULL CHECK (octet_length(intent_fingerprint) = 32),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    review_opened_at TIMESTAMPTZ,
    review_scope TEXT,
    review_generation JSONB CHECK (jsonb_typeof(review_generation) = 'array'),
    replay_projects TEXT[] NOT NULL DEFAULT '{}',
    resolved_at TIMESTAMPTZ,
    resolved_by TEXT,
    resolution_reason TEXT CHECK (char_length(resolution_reason) BETWEEN 1 AND 200),
    resolution TEXT CHECK (resolution IN ('dismissed', 'retired')),
    CHECK (num_nonnulls(resolved_by, resolution_reason, resolution) IN (0, 3)),
    UNIQUE (user_id, operation_id)
);

CREATE TABLE system.studio_legacy_replays (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id TEXT NOT NULL,
    key TEXT NOT NULL,
    scope TEXT NOT NULL,
    request_fingerprint BYTEA CHECK (octet_length(request_fingerprint) = 32),
    origin_device_id TEXT,
    project_hint TEXT,
    required_project TEXT,
    project_id TEXT,
    review_generation JSONB,
    resolved_by TEXT,
    resolution_reason TEXT CHECK (char_length(resolution_reason) BETWEEN 1 AND 200),
    resolved_at TIMESTAMPTZ,
    CHECK (num_nonnulls(resolved_by, resolution_reason, resolved_at) IN (0, 3)),
    UNIQUE (user_id, key, scope),
    FOREIGN KEY (user_id, key, scope) REFERENCES system.idempotency (user_id, key, scope)
);

CREATE TABLE system.studio_retirement_authority (
    wristband_id TEXT NOT NULL,
    project_id TEXT NOT NULL,
    user_id TEXT NOT NULL,
    device_id TEXT NOT NULL,
    generations JSONB NOT NULL CHECK (jsonb_typeof(generations) = 'object'),
    retirement_scope TEXT NOT NULL DEFAULT '',
    delete_root UUID,
    UNIQUE NULLS NOT DISTINCT (wristband_id, delete_root)
);

CREATE TABLE system.studio_production_reports (
    run_key TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    request_fingerprint BYTEA NOT NULL CHECK (octet_length(request_fingerprint) = 32),
    body JSONB NOT NULL
);

-- Call in the same transaction as the authoritative business change.
CREATE FUNCTION system.enqueue_outbox(
    p_consumer TEXT, p_event_type TEXT, p_aggregate_id TEXT, p_organizer_id UUID,
    p_correlation_id UUID, p_causation_id UUID, p_data JSONB,
    p_request_user_id TEXT DEFAULT NULL, p_request_key TEXT DEFAULT NULL, p_request_scope TEXT DEFAULT NULL
) RETURNS UUID LANGUAGE plpgsql AS $$
DECLARE
    event_id UUID := gen_random_uuid();
BEGIN
    INSERT INTO system.outbox_events (id, event_type, aggregate_id, organizer_id, correlation_id,
                                     causation_id, data, request_user_id, request_key, request_scope)
    VALUES (event_id, p_event_type, p_aggregate_id, p_organizer_id, COALESCE(p_correlation_id, event_id),
            p_causation_id, p_data, p_request_user_id, p_request_key, p_request_scope);
    INSERT INTO system.jobs (consumer, outbox_id) VALUES (p_consumer, event_id);
    RETURN event_id;
END;
$$;

-- Authenticate, validate and minimize the provider payload before intake. ACK after commit.
CREATE FUNCTION system.accept_inbox(
    p_consumer TEXT, p_source TEXT, p_account_ref TEXT, p_delivery_id TEXT,
    p_fingerprint BYTEA, p_data JSONB
) RETURNS TABLE (event_id UUID, disposition TEXT) LANGUAGE plpgsql AS $$
DECLARE
    existing system.inbox_events%ROWTYPE;
BEGIN
    LOOP
        INSERT INTO system.inbox_events (source, account_ref, delivery_id, fingerprint, data)
        VALUES (p_source, p_account_ref, p_delivery_id, p_fingerprint, p_data)
        ON CONFLICT (source, account_ref, delivery_id) DO NOTHING
        RETURNING id INTO event_id;
        IF FOUND THEN
            INSERT INTO system.jobs (consumer, inbox_id) VALUES (p_consumer, event_id);
            disposition := 'accepted';
            RETURN NEXT;
            RETURN;
        END IF;

        -- A new statement observes the winner's commit after the unique-index wait.
        SELECT * INTO existing FROM system.inbox_events
        WHERE source = p_source AND account_ref = p_account_ref AND delivery_id = p_delivery_id
        FOR UPDATE;
        EXIT WHEN FOUND;
    END LOOP;

    event_id := existing.id;
    disposition := 'duplicate';
    IF existing.fingerprint <> p_fingerprint THEN
        UPDATE system.inbox_events SET conflict_at = clock_timestamp()
        WHERE id = event_id AND conflict_at IS NULL;
        disposition := 'conflict';
    END IF;
    RETURN NEXT;
END;
$$;

-- End the claim transaction before starting network I/O. Each claim has a new fencing token.
CREATE FUNCTION system.claim_job(p_consumer TEXT, p_lease_seconds INTEGER)
RETURNS SETOF system.jobs LANGUAGE plpgsql AS $$
DECLARE
    due_at TIMESTAMPTZ := clock_timestamp();
BEGIN
    IF p_lease_seconds IS NULL OR p_lease_seconds <= 0 THEN
        RAISE EXCEPTION 'lease duration must be positive' USING ERRCODE = '22023';
    END IF;
    RETURN QUERY
        WITH candidate AS (
            SELECT j.id FROM system.jobs AS j
            WHERE j.consumer = p_consumer
              AND ((j.state = 'pending' AND j.available_at <= due_at)
                OR (j.state = 'leased' AND j.lease_until <= due_at))
            ORDER BY CASE WHEN j.state = 'leased' THEN j.lease_until ELSE j.available_at END, j.id
            LIMIT 1 FOR UPDATE SKIP LOCKED
        )
        UPDATE system.jobs AS j
        SET state = 'leased', attempts = j.attempts + 1, lease_token = gen_random_uuid(),
            lease_until = clock_timestamp() + make_interval(secs => p_lease_seconds)
        FROM candidate WHERE j.id = candidate.id
        RETURNING j.*;
END;
$$;

-- For a local effect, apply the effect and settle in one transaction; roll back on false.
CREATE FUNCTION system.settle_job(
    p_job_id UUID, p_lease_token UUID, p_result system.job_result, p_failure system.job_failure
) RETURNS BOOLEAN LANGUAGE plpgsql AS $$
BEGIN
    IF p_result IS NULL OR (p_result = 'succeeded') <> (p_failure IS NULL)
       OR (p_result = 'retry' AND p_failure <> 'transient') THEN
        RAISE EXCEPTION 'invalid job result and failure combination' USING ERRCODE = '22023';
    END IF;

    -- Check time after locking, so a completion delayed by a lock cannot outlive its lease.
    PERFORM FROM system.jobs WHERE id = p_job_id AND state = 'leased'
        AND lease_token = p_lease_token FOR UPDATE;
    IF NOT FOUND THEN
        RETURN FALSE;
    END IF;
    UPDATE system.jobs
    SET state = CASE p_result
            WHEN 'succeeded' THEN 'succeeded'::system.job_state
            WHEN 'retry' THEN 'pending'::system.job_state
            WHEN 'failed' THEN 'failed'::system.job_state
        END,
        -- Equal jitter over half to all of the exponential ceiling, capped at one minute.
        available_at = CASE WHEN p_result = 'retry' THEN
            clock_timestamp() + make_interval(secs =>
                LEAST(60, power(2, LEAST(attempts - 1, 6))) * (0.5 + random() / 2))
            ELSE available_at END,
        lease_token = NULL, lease_until = NULL, failure = p_failure
    WHERE id = p_job_id AND lease_until > clock_timestamp();
    RETURN FOUND;
END;
$$;
