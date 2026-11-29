# KEMXTRI server

The Hub runs on Axum and PostgreSQL 17. It serves the Hub API and the
organizer portal's existing internal pricing routes. KEMXTRI Console and
the portal's business tables still use their existing local SQLite stores
at this stage.

## Local development

Copy [the development environment example](../../deploy/dev/.env.example) to
`deploy/dev/.env` and set three distinct development passwords. Use URL-safe
characters for the two login passwords or percent-encode them in connection
strings. Run `pnpm hub:db` from the repository root. PostgreSQL listens on
`127.0.0.1:5433` and initializes the `kemxtri` database with separate
`kemxtri_server` and `kemxtri_auth` logins.

Set the server connection and start it from a PowerShell terminal.

```powershell
$env:DATABASE_URL = "postgresql://kemxtri_server:<server-password>@127.0.0.1:5433/kemxtri"
$env:BETTER_AUTH_SECRET = "<development secret of at least 32 characters>"
cargo run --locked -p kemxtri-server
```

The server defaults to `HOST=127.0.0.1`, `PORT=8080`,
`PUBLIC_ORIGIN=http://localhost:3001` and `FILES_DIR=/data/files`. Set
`PUBLIC_ORIGIN` to the allowed browser origin if the web app runs elsewhere.
`GET /health` returns `200 ok` when the server can reach PostgreSQL.
Startup waits up to 60 seconds for PostgreSQL, checking every two seconds.

Set the auth connection in a second terminal and run the web app. Use the
same `BETTER_AUTH_SECRET` as the server.

```powershell
$env:DATABASE_URL = "postgresql://kemxtri_auth:<auth-password>@127.0.0.1:5433/kemxtri"
$env:BETTER_AUTH_SECRET = "<same development secret>"
$env:PORTAL_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) "kemxtri-hub-portal"
$env:PORTAL_ORIGIN = "http://localhost:3001"
$env:SERVER_URL = "http://127.0.0.1:8080"
pnpm --filter main dev
```

Better Auth migrates its tables in the `auth` schema. The auth login owns the
schema and grants the server login read access to `auth.user` and `auth.session`
as part of that migration. Use the [Owner CLI](../../deploy/portal/README.md#create-the-first-owner)
to create a verified internal Owner. Public signup creates organizers.

For scratch verification, create databases named `kemxtri_scratch_*`, give
`kemxtri_server` CREATE on the database and the `public` schema, and create
`auth` with `kemxtri_auth` as its owner. Drop the scratch databases after use.
The Hub server builds on Rust 1.92. Use Rust 1.93 or later for the pinned
Specta generator.

## Commands

Send `POST /api/v1/rpc/<command>` with a camelCase JSON arguments object.
The request limit is 25 MiB and the HTTP deadline is 30 seconds. Errors use
`CommandError` with `kind`, `message`, localized `text`, and `field` for input
errors.

| Access | Allowed callers |
| --- | --- |
| Public | Anyone |
| Signed | Any active account |
| Internal | KEMXTRI internal accounts |
| Owner | Internal accounts with the Owner role |

`app_info` is public and returns `apiVersion` and `serverTimeMs`.
`whoami` requires a session and returns `userId`, `kind`, `role`, `name` and
`email`. Send `Authorization: Bearer <token>` using the token from Better Auth's
sign-in response or its signed `set-auth-token` header. Disabled accounts and
missing, expired or revoked sessions receive `401 error.auth.signedOut`.
A signed-in caller without the required access receives `403 error.auth.forbidden`.

Add commands to the registry in [`src/rpc/mod.rs`](src/rpc/mod.rs) with their
access, argument fields, return type and changed topics. Run `pnpm api:client`
after changing the registry or its types. The generated `@workspace/api-client`
methods take positional arguments in registry order, followed by optional
request options.

### Idempotency and versioning

For a signed write, send a fresh `Idempotency-Key` of 1–100 characters. Reuse the
same key when retrying that write. The first transaction claims the key and saves
its response. Concurrent duplicates wait for it and replay the stored status and
body. Reusing a key for a different command returns 409. A server failure rolls
back the claim so the client can retry. Responses expire after seven days.

Editable records carry `version BIGINT NOT NULL DEFAULT 1`. Save commands take
`expectedVersion` and match it in the update, incrementing `version` atomically.
A stale version returns Conflict (`409`, `error.conflict`).

### Audit context

Each command runs in one PostgreSQL transaction. Module writes record
`changed_by TEXT NOT NULL` from the actor's user ID, `changed_at_ms BIGINT NOT NULL`
as Unix milliseconds, and a nullable `device_id UUID` from the actor. The server
ignores an invalid `X-Device-Id` header.

## Live events

`GET /api/v1/events` requires a bearer token. It sends SSE `changed` events with
data such as `{"topic":"sales"}`, an initial 3-second retry, and a comment heartbeat
every 25 seconds. Topics are `partners`, `inventory`, `sales`, `purchasing`,
`finance`, `studio`, `portal` and `users`.

A successful write publishes its declared topics after commit as the server
releases the RPC response body. A response replay never publishes again. Clients
process RPC replies and SSE notifications independently on their respective
connections. In the TypeScript client, `subscribe` retries with 3-to-30-second
backoff. Invalidate the relevant data in `onTopic` and refresh all subscribed
data in `onReconnect` to include changes made during the gap.
