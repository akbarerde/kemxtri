-- Run against a disposable database after system migration 3.
BEGIN;
CREATE TEMP TABLE fixture_orders (id TEXT PRIMARY KEY);
CREATE TEMP TABLE fixture_consumer_effects (inbox_id UUID PRIMARY KEY);
COMMIT;

BEGIN;
INSERT INTO system.idempotency (user_id, key, scope, command, status, body, created_at_ms) VALUES
    ('fixture-scope', 'same', 'tenant-a', 'confirm', 200, '"a"', 1),
    ('fixture-scope', 'same', 'tenant-b', 'confirm', 200, '"b"', 1);
SELECT system.enqueue_outbox('fixture-send', 'order.confirmed.v1', 'scoped', NULL, NULL, NULL, '{}',
                             'fixture-scope', 'same', 'tenant-a');
SELECT system.expire_idempotency(2);
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM system.idempotency WHERE user_id = 'fixture-scope' AND key = 'same'
                   AND scope = 'tenant-a' AND NOT result_expired AND body = '"a"')
       OR NOT EXISTS (SELECT FROM system.idempotency WHERE user_id = 'fixture-scope' AND key = 'same'
                      AND scope = 'tenant-b' AND result_expired AND body = 'null') THEN
        RAISE EXCEPTION 'scoped expiry did not preserve the unresolved job claim and compact the other claim';
    END IF;
END;
$$;
ROLLBACK;

BEGIN;
INSERT INTO fixture_orders VALUES ('rolled-back');
SELECT system.enqueue_outbox('fixture-send', 'order.confirmed.v1', 'rolled-back', NULL, NULL, NULL, '{}');
ROLLBACK;

DO $$
BEGIN
    IF EXISTS (SELECT FROM fixture_orders) OR EXISTS (SELECT FROM system.outbox_events)
       OR EXISTS (SELECT FROM system.jobs) THEN
        RAISE EXCEPTION 'rollback persisted a business row, event or job';
    END IF;
END;
$$;

BEGIN;
INSERT INTO fixture_orders VALUES ('committed');
SAVEPOINT rejected_write;
SELECT system.enqueue_outbox('fixture-send', 'order.confirmed.v1', 'rejected', NULL, NULL, NULL, '{}');
ROLLBACK TO SAVEPOINT rejected_write;
SELECT system.enqueue_outbox('fixture-send', 'order.confirmed.v1', 'committed', NULL, NULL, NULL, '{}');
COMMIT;

BEGIN;
DO $$
DECLARE
    first_claim system.jobs;
    second_claim system.jobs;
    third_claim system.jobs;
    event system.outbox_events;
    retry_at TIMESTAMPTZ;
    before_retry TIMESTAMPTZ;
    after_retry TIMESTAMPTZ;
BEGIN
    SELECT * INTO STRICT event FROM system.outbox_events;
    IF event.aggregate_id <> 'committed' OR event.id <> event.correlation_id
       OR NOT EXISTS (SELECT FROM fixture_orders WHERE id = event.aggregate_id) THEN
        RAISE EXCEPTION 'commit did not preserve the business row and its outbox event';
    END IF;
    IF EXISTS (SELECT FROM system.claim_job('other-consumer', 60)) THEN
        RAISE EXCEPTION 'another consumer took the job';
    END IF;

    SELECT * INTO STRICT first_claim FROM system.claim_job('fixture-send', 60);
    IF first_claim.outbox_id IS DISTINCT FROM event.id OR first_claim.attempts <> 1
       OR EXISTS (SELECT FROM system.claim_job('fixture-send', 60)) THEN
        RAISE EXCEPTION 'first claim did not reserve the committed event';
    END IF;
    UPDATE system.jobs SET lease_until = clock_timestamp() - interval '1 second'
    WHERE id = first_claim.id;
    IF system.settle_job(first_claim.id, first_claim.lease_token, 'succeeded', NULL) THEN
        RAISE EXCEPTION 'expired lease settled before reclaim';
    END IF;

    SELECT * INTO STRICT second_claim FROM system.claim_job('fixture-send', 60);
    IF second_claim.id <> first_claim.id OR second_claim.attempts <> 2
       OR second_claim.lease_token = first_claim.lease_token
       OR system.settle_job(first_claim.id, first_claim.lease_token, 'succeeded', NULL) THEN
        RAISE EXCEPTION 'reclaim failed to fence the first worker';
    END IF;
    before_retry := clock_timestamp();
    IF NOT system.settle_job(second_claim.id, second_claim.lease_token, 'retry', 'transient') THEN
        RAISE EXCEPTION 'live worker could not schedule a retry';
    END IF;
    after_retry := clock_timestamp();
    SELECT available_at INTO STRICT retry_at FROM system.jobs WHERE id = second_claim.id;
    IF retry_at < before_retry + interval '1 second' OR retry_at > after_retry + interval '2 seconds'
       OR EXISTS (SELECT FROM system.claim_job('fixture-send', 60)) THEN
        RAISE EXCEPTION 'retry failed the jitter window or was visible early';
    END IF;

    UPDATE system.jobs SET available_at = clock_timestamp() - interval '1 second' WHERE id = second_claim.id;
    SELECT * INTO STRICT third_claim FROM system.claim_job('fixture-send', 60);
    IF third_claim.outbox_id IS DISTINCT FROM event.id OR third_claim.attempts <> 3 THEN
        RAISE EXCEPTION 'retry did not recover the original event';
    END IF;
    IF NOT system.settle_job(third_claim.id, third_claim.lease_token, 'succeeded', NULL) THEN
        RAISE EXCEPTION 'live retry did not complete the original event';
    END IF;
    IF system.settle_job(third_claim.id, third_claim.lease_token, 'succeeded', NULL)
       OR EXISTS (SELECT FROM system.claim_job('fixture-send', 60)) THEN
        RAISE EXCEPTION 'completed job was eligible for another completion or claim';
    END IF;

    PERFORM system.enqueue_outbox('fixture-send', 'order.confirmed.v1', 'capped', NULL, NULL, NULL, '{}');
    UPDATE system.jobs SET attempts = 2000 WHERE consumer = 'fixture-send' AND state = 'pending';
    SELECT * INTO STRICT third_claim FROM system.claim_job('fixture-send', 60);
    before_retry := clock_timestamp();
    IF NOT system.settle_job(third_claim.id, third_claim.lease_token, 'retry', 'transient') THEN
        RAISE EXCEPTION 'live high-attempt claim could not schedule a retry';
    END IF;
    after_retry := clock_timestamp();
    SELECT available_at INTO STRICT retry_at FROM system.jobs WHERE id = third_claim.id;
    IF retry_at < before_retry + interval '30 seconds' OR retry_at > after_retry + interval '60 seconds' THEN
        RAISE EXCEPTION 'high-attempt backoff exceeded the capped jitter window';
    END IF;
END;
$$;

DO $$
DECLARE
    first_id UUID;
    recorded_at TIMESTAMPTZ;
    delivery RECORD;
    job system.jobs;
BEGIN
    SELECT * INTO STRICT delivery FROM system.accept_inbox('fixture-pay', 'fixture', 'a', 'one',
        decode(repeat('01', 32), 'hex'), '{"receipt":"first"}');
    first_id := delivery.event_id;
    IF delivery.disposition <> 'accepted' OR
       (SELECT count(*) FROM system.jobs WHERE inbox_id = first_id) <> 1 THEN
        RAISE EXCEPTION 'first inbox delivery did not persist exactly one job';
    END IF;

    SELECT * INTO STRICT delivery FROM system.accept_inbox('fixture-pay', 'fixture', 'a', 'one',
        decode(repeat('01', 32), 'hex'), '{"receipt":"first"}');
    IF delivery.disposition <> 'duplicate' OR delivery.event_id <> first_id THEN
        RAISE EXCEPTION 'repeated inbox delivery did not reuse its original record';
    END IF;
    SELECT * INTO STRICT delivery FROM system.accept_inbox('fixture-pay', 'fixture', 'a', 'one',
        decode(repeat('02', 32), 'hex'), '{"receipt":"different"}');
    SELECT conflict_at INTO STRICT recorded_at FROM system.inbox_events WHERE id = first_id;
    IF delivery.disposition <> 'conflict' OR delivery.event_id <> first_id OR recorded_at IS NULL THEN
        RAISE EXCEPTION 'mismatched delivery did not record a durable conflict';
    END IF;
    PERFORM FROM system.accept_inbox('fixture-pay', 'fixture', 'a', 'one',
        decode(repeat('02', 32), 'hex'), '{"receipt":"different"}');
    IF NOT EXISTS (SELECT FROM system.inbox_events WHERE id = first_id
                   AND data = '{"receipt":"first"}' AND conflict_at = recorded_at)
       OR (SELECT count(*) FROM system.jobs WHERE inbox_id = first_id) <> 1 THEN
        RAISE EXCEPTION 'inbox conflict overwrote original data or queued another job';
    END IF;

    SELECT * INTO STRICT delivery FROM system.accept_inbox('fixture-pay', 'fixture', 'b', 'one',
        decode(repeat('02', 32), 'hex'), '{"receipt":"different account"}');
    IF delivery.disposition <> 'accepted' OR delivery.event_id = first_id
       OR (SELECT count(*) FROM system.jobs WHERE consumer = 'fixture-pay') <> 2 THEN
        RAISE EXCEPTION 'inbox failed to partition delivery IDs by provider account';
    END IF;

    SELECT * INTO STRICT job FROM system.claim_job('fixture-pay', 60);
    IF NOT system.settle_job(job.id, job.lease_token, 'failed', 'provider_outcome_unknown') THEN
        RAISE EXCEPTION 'unable to preserve an ambiguous provider result for review';
    END IF;
    IF NOT EXISTS (SELECT FROM system.jobs WHERE id = job.id AND state = 'failed'
                   AND failure = 'provider_outcome_unknown' AND lease_token IS NULL) THEN
        RAISE EXCEPTION 'failure or local lookup reference was lost';
    END IF;

    SELECT * INTO STRICT job FROM system.claim_job('fixture-pay', 60);
    BEGIN
        INSERT INTO fixture_consumer_effects VALUES (job.inbox_id);
        IF NOT system.settle_job(job.id, job.lease_token, 'succeeded', NULL) THEN
            RAISE EXCEPTION 'live consumer could not settle its local effect';
        END IF;
        RAISE SQLSTATE 'F0108' USING MESSAGE = 'fixture consumer rollback';
    EXCEPTION WHEN SQLSTATE 'F0108' THEN
        NULL;
    END;
    IF EXISTS (SELECT FROM fixture_consumer_effects)
       OR NOT EXISTS (SELECT FROM system.jobs WHERE id = job.id AND state = 'leased') THEN
        RAISE EXCEPTION 'local effect and completion did not roll back together';
    END IF;
    INSERT INTO fixture_consumer_effects VALUES (job.inbox_id);
    IF NOT system.settle_job(job.id, job.lease_token, 'succeeded', NULL) THEN
        RAISE EXCEPTION 'committed retry could not settle the local effect';
    END IF;
    IF (SELECT count(*) FROM fixture_consumer_effects) <> 1
       OR EXISTS (SELECT FROM system.claim_job('fixture-pay', 60)) THEN
        RAISE EXCEPTION 'consumer did not persist exactly one effect with completion';
    END IF;
END;
$$;
COMMIT;

BEGIN;
SELECT * FROM system.accept_inbox('fixture-pay', 'fixture', 'a', 'rolled-back',
    decode(repeat('03', 32), 'hex'), '{}');
ROLLBACK;

DO $$
BEGIN
    IF (SELECT count(*) FROM system.inbox_events) <> 2
       OR (SELECT count(*) FROM system.jobs WHERE inbox_id IS NOT NULL) <> 2 THEN
        RAISE EXCEPTION 'rolled-back intake persisted an inbox event or job';
    END IF;
END;
$$;
