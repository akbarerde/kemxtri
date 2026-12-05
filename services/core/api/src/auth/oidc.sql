ALTER TABLE accounts.users
    ADD COLUMN oidc_issuer TEXT,
    ADD COLUMN oidc_subject TEXT,
    ADD COLUMN google_subject_proven BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN legacy_password_recovery_required BOOLEAN NOT NULL DEFAULT FALSE,
    ADD CONSTRAINT users_proven_google_subject CHECK (NOT google_subject_proven OR google_subject IS NOT NULL),
    ADD CONSTRAINT users_oidc_pair CHECK (
        (oidc_issuer IS NULL AND oidc_subject IS NULL)
        OR (oidc_issuer IS NOT NULL AND oidc_subject IS NOT NULL
            AND oidc_issuer <> '' AND oidc_subject <> '')
    ),
    ADD CONSTRAINT users_oidc_identity UNIQUE (oidc_issuer, oidc_subject);

-- V1 used the same purpose for staff invitations and email-only resets.
-- An Owner must reissue a purpose-bound invitation for these pending accounts.
DELETE FROM accounts.links l USING accounts.users u
WHERE l.user_id=u.id AND l.purpose='reset' AND u.kind='internal' AND u.password IS NULL;

ALTER TABLE accounts.sessions
    ADD COLUMN application TEXT,
    ADD COLUMN authenticated_at TIMESTAMPTZ,
    ADD COLUMN last_activity_at TIMESTAMPTZ,
    ADD CONSTRAINT sessions_app_profile CHECK (
        (application IS NULL AND authenticated_at IS NULL AND last_activity_at IS NULL)
        OR (application IS NOT NULL AND authenticated_at IS NOT NULL AND last_activity_at IS NOT NULL
            AND application IN ('main','organizer','team','console','studio')
            AND last_activity_at >= authenticated_at AND expires_at > authenticated_at)
    );

CREATE TABLE accounts.oidc_flows (
    state_hash TEXT PRIMARY KEY,
    browser_hash TEXT,
    application TEXT NOT NULL CHECK (application IN ('main','organizer','team','console','studio')),
    origin TEXT NOT NULL,
    nonce TEXT NOT NULL,
    provider_verifier TEXT NOT NULL,
    evidence_kind TEXT CHECK (evidence_kind IN ('password','google','recovery')),
    evidence_value TEXT,
    native_redirect TEXT,
    native_challenge TEXT,
    native_state TEXT,
    started_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    claimed BOOLEAN NOT NULL DEFAULT FALSE,
    web_session_hash TEXT,
    expires_at TIMESTAMPTZ NOT NULL,
    CHECK ((evidence_kind IS NULL) = (evidence_value IS NULL)),
    CHECK ((application IN ('console','studio') AND native_redirect IS NOT NULL
               AND native_challenge IS NOT NULL AND native_state IS NOT NULL)
           OR (application IN ('main','organizer','team') AND native_redirect IS NULL
               AND native_challenge IS NULL AND native_state IS NULL))
);

CREATE TABLE accounts.oidc_signouts (
    token_hash TEXT PRIMARY KEY,
    application TEXT NOT NULL,
    origin TEXT NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE accounts.oidc_handoffs (
    code_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES accounts.users(id) ON DELETE CASCADE,
    application TEXT NOT NULL CHECK (application IN ('console','studio')),
    origin TEXT NOT NULL,
    challenge TEXT NOT NULL,
    authenticated_at TIMESTAMPTZ NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE TABLE accounts.oidc_revocations (
    issuer TEXT NOT NULL,
    subject TEXT NOT NULL,
    event_hash TEXT NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (issuer, subject, event_hash)
);

CREATE INDEX ON accounts.oidc_revocations (issuer, subject, received_at DESC);
