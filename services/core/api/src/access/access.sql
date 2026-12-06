-- F01-07 identity_access v1. Nothing here grants access from the legacy kind or role.
-- Rows are written by Core and the operator commands only.

-- Platform work grants for internal staff, issued after a reviewed assignment.
CREATE TABLE identity.platform_grants (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    permission TEXT NOT NULL CHECK (permission ~ '^[a-z][a-z0-9_]*([.][a-z][a-z0-9_]*)+$'),
    case_ref TEXT NOT NULL CHECK (case_ref ~ '^[A-Za-z0-9_-]{1,128}$'),
    granted_by TEXT NOT NULL CHECK (granted_by ~ '^[A-Za-z0-9_-]{1,128}$'),
    granted_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    revoked_at TIMESTAMPTZ,
    revoked_by TEXT CHECK (revoked_by ~ '^[A-Za-z0-9_-]{1,128}$'),
    CHECK ((revoked_at IS NULL) = (revoked_by IS NULL))
);
CREATE UNIQUE INDEX platform_grants_active ON identity.platform_grants (user_id, permission)
    WHERE revoked_at IS NULL;

-- One row per account once it needs an access decision. A missing row is generation 1.
CREATE TABLE identity.access_state (
    user_id UUID PRIMARY KEY REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    generation BIGINT NOT NULL DEFAULT 1 CHECK (generation >= 1),
    phase TEXT NOT NULL DEFAULT 'active'
        CHECK (phase IN ('active', 'verify-owner', 'revoke', 'enroll')),
    case_ref TEXT CHECK (case_ref ~ '^[A-Za-z0-9_-]{1,128}$'),
    case_generation BIGINT,
    CHECK (
        (phase = 'active' AND generation = 1 AND case_ref IS NULL AND case_generation IS NULL)
        OR (phase = 'active' AND generation > 1 AND case_ref IS NOT NULL AND case_generation = generation)
        OR (phase = 'verify-owner' AND case_ref IS NOT NULL AND case_generation = generation + 1)
        OR (phase IN ('revoke', 'enroll') AND case_ref IS NOT NULL AND case_generation = generation)
    )
);

CREATE TABLE identity.recovery_cases (
    case_ref TEXT PRIMARY KEY CHECK (case_ref ~ '^[A-Za-z0-9_-]{1,128}$'),
    user_id UUID NOT NULL REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    generation BIGINT NOT NULL CHECK (generation >= 2),
    opened_by TEXT NOT NULL CHECK (opened_by ~ '^[A-Za-z0-9_-]{1,128}$'),
    opened_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    failed_verifications INTEGER NOT NULL DEFAULT 0 CHECK (failed_verifications >= 0),
    owner_verified_by TEXT CHECK (owner_verified_by ~ '^[A-Za-z0-9_-]{1,128}$'),
    owner_verified_at TIMESTAMPTZ,
    app_sessions_revoked_at TIMESTAMPTZ,
    provider_sessions_revoked_at TIMESTAMPTZ,
    provider_factors_revoked_at TIMESTAMPTZ,
    enrolled_at TIMESTAMPTZ,
    closed_at TIMESTAMPTZ,
    UNIQUE (user_id, generation),
    -- The officer who opened the case cannot also confirm the owner.
    CHECK (owner_verified_by IS NULL OR owner_verified_by <> opened_by),
    CHECK ((owner_verified_by IS NULL) = (owner_verified_at IS NULL))
);

-- Credentials the identity provider confirms for an account. `device_ref` is the
-- adapter's attestation of the authenticator. A credential without one never counts.
CREATE TABLE identity.mfa_factors (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    provider_ref TEXT NOT NULL CHECK (provider_ref = btrim(provider_ref) AND provider_ref <> ''),
    device_ref TEXT NOT NULL CHECK (device_ref = btrim(device_ref) AND device_ref <> ''),
    generation BIGINT NOT NULL CHECK (generation >= 1),
    case_ref TEXT CHECK (case_ref ~ '^[A-Za-z0-9_-]{1,128}$'),
    registered_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    revoked_at TIMESTAMPTZ,
    CHECK ((generation = 1) = (case_ref IS NULL)),
    UNIQUE (user_id, provider_ref)
);
CREATE INDEX mfa_factors_active ON identity.mfa_factors (user_id) WHERE revoked_at IS NULL;

-- Ties each application session to the account generation and to what the provider
-- confirmed about its login. Sessions without a row never satisfy an access decision.
CREATE TABLE identity.session_proofs (
    token_hash TEXT PRIMARY KEY REFERENCES accounts.sessions(token_hash) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES identity.user_refs(id) ON DELETE CASCADE,
    generation BIGINT NOT NULL CHECK (generation >= 1),
    case_ref TEXT CHECK (case_ref ~ '^[A-Za-z0-9_-]{1,128}$'),
    user_verified BOOLEAN NOT NULL DEFAULT FALSE,
    factor_ref TEXT CHECK (factor_ref = btrim(factor_ref) AND factor_ref <> ''),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    CHECK (NOT user_verified OR factor_ref IS NOT NULL)
);
CREATE INDEX session_proofs_user ON identity.session_proofs (user_id);

-- What the provider adapter confirmed about one login, written before the session
-- exists. Core copies it to the session only when the generation still matches.
CREATE TABLE identity.login_evidence (
    issuer TEXT NOT NULL CHECK (issuer <> ''),
    subject TEXT NOT NULL CHECK (subject <> ''),
    auth_time TIMESTAMPTZ NOT NULL,
    generation BIGINT NOT NULL CHECK (generation >= 1),
    credential_ref TEXT NOT NULL CHECK (credential_ref = btrim(credential_ref) AND credential_ref <> ''),
    user_verified BOOLEAN NOT NULL,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (issuer, subject, auth_time)
);
