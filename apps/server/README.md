# KEMXTRI server

Each command runs in one PostgreSQL transaction. Module writes record
`changed_by TEXT NOT NULL` from the actor's user ID, `changed_at_ms BIGINT NOT NULL`
as Unix milliseconds, and a nullable `device_id UUID` from the actor when the
client provides one.

Editable records carry `version BIGINT NOT NULL DEFAULT 1`. Save commands take
`expectedVersion` and match it in the update, incrementing `version` atomically.
A stale version returns Conflict (`409`, `error.conflict`).
