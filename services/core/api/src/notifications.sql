-- One row per issued challenge email. The producer inserts it in the same
-- transaction that issues the challenge, with an outbox job (system.jobs).
-- The id is the stable delivery identity and the Resend idempotency key.
CREATE TABLE notifications.deliveries (
    id UUID PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('verification', 'password-reset', 'internal-invitation')),
    template_version SMALLINT NOT NULL CHECK (template_version > 0),
    locale TEXT NOT NULL CHECK (locale IN ('id', 'en')),
    state TEXT NOT NULL DEFAULT 'queued' CHECK (state IN (
        'queued', 'accepted', 'delayed', 'delivered', 'bounced', 'failed', 'suppressed',
        'complained', 'local_captured', 'local_capture_failed', 'unconfigured', 'superseded',
        'expired', 'rejected', 'review')),
    -- Hash of the accounts.links token. It also ties the email to its challenge:
    -- a consumed, replaced, expired or released challenge supersedes the send.
    challenge_hash TEXT NOT NULL UNIQUE,
    -- Sensitive mail content. It lives only while the email is queued.
    recipient TEXT,
    link TEXT,
    display_name TEXT,
    sender TEXT,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    first_attempt_at TIMESTAMPTZ,
    may_have_sent BOOLEAN NOT NULL DEFAULT FALSE,
    provider_id UUID UNIQUE,
    last_event_ms BIGINT,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    CHECK (state = 'queued' OR (recipient IS NULL AND link IS NULL AND display_name IS NULL)),
    CHECK (state NOT IN ('accepted', 'delayed', 'delivered', 'bounced', 'failed', 'suppressed', 'complained')
        OR provider_id IS NOT NULL)
);
