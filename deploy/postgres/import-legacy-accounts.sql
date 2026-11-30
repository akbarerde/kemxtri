-- Run after the Rust app initializes accounts against the same PostgreSQL database.
-- Use a database administrator. Existing Rust accounts win on conflicts.
BEGIN;
INSERT INTO accounts.users (id,email,name,password,verified,disabled,kind,role,google_subject)
SELECT u.id, lower(u.email), u.name, credential.password, u."emailVerified", u.disabled,
    u.kind, u.role, google."accountId"
FROM auth."user" u
LEFT JOIN LATERAL (
    SELECT password FROM auth.account
    WHERE "userId"=u.id AND "providerId"='credential' ORDER BY id LIMIT 1
) credential ON true
LEFT JOIN LATERAL (
    SELECT "accountId" FROM auth.account
    WHERE "userId"=u.id AND "providerId"='google' ORDER BY id LIMIT 1
) google ON true
ON CONFLICT DO NOTHING;
COMMIT;