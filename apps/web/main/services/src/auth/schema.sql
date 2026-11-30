CREATE TABLE accounts.users (
    id TEXT PRIMARY KEY, email TEXT NOT NULL UNIQUE, name TEXT NOT NULL, password TEXT,
    verified BOOLEAN NOT NULL DEFAULT FALSE, disabled BOOLEAN NOT NULL DEFAULT FALSE,
    kind TEXT NOT NULL DEFAULT 'organizer', role TEXT, google_subject TEXT UNIQUE
);
CREATE TABLE accounts.sessions (
    token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL REFERENCES accounts.users ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX ON accounts.sessions(user_id);
CREATE TABLE accounts.links (
    token_hash TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES accounts.users ON DELETE CASCADE,
    purpose TEXT NOT NULL, expires_at TIMESTAMPTZ NOT NULL
);
CREATE TABLE accounts.attempts (
    key TEXT PRIMARY KEY, count INT NOT NULL, until TIMESTAMPTZ NOT NULL
);
