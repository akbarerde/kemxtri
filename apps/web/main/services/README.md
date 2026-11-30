# KEMXTRI server

The Rust service (`kemxtri-server`, in this folder) runs on Axum and PostgreSQL
17. One process serves two web apps, chosen by the request's `Host`: the **Ticket
Marketplace** (`apps/web/main`, for attendees) and the **Organizer** dashboard
(`apps/web/organizer`). It also serves the Hub API, account sign-in, the
dashboard's data routes and the Console sync routes. TypeScript runs only in
the browser. KEMXTRI Console and the organizer data still use their existing
local SQLite stores at this stage.

## Local development

Copy [the development environment example](../../../deploy/dev/.env.example) to
`deploy/dev/.env` and set two distinct development passwords. Use URL-safe
characters for the server password or percent-encode it in the connection
string. Run `pnpm hub:db` from the repository root. PostgreSQL listens on
`127.0.0.1:5433` and initializes the `kemxtri` database with a `kemxtri_server`
login that owns every schema the server creates.

Start the server from a PowerShell terminal.

```powershell
$env:DATABASE_URL = "postgresql://kemxtri_server:<server-password>@127.0.0.1:5433/kemxtri"
$env:ORGANIZER_DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) "kemxtri-hub-organizer"
cargo run --locked -p kemxtri-server
```

In more terminals run `pnpm --filter organizer dev` (dashboard on port 3001) and
`pnpm --filter main dev` (marketplace on port 3002). Vite proxies `/api` to the
server on port 8080 and keeps the browser's `Host`, so the server knows which
site each request belongs to. Set `KEMXTRI_DEV_SERVER` if the server listens
elsewhere. For a production-like run, build both apps and give each site its own
origin (for example `localhost` and `organizer.localhost`) in
`MARKETPLACE_ORIGIN` and `ORGANIZER_ORIGIN`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | required | PostgreSQL connection for the server login |
| `ORGANIZER_DATA_DIR` | required | Organizer SQLite data, daily backups and uploaded files |
| `ORGANIZER_ORIGIN` | `http://localhost:3001` | Dashboard origin; sets cookie names, link targets and the allowed `Origin` |
| `MARKETPLACE_ORIGIN` | `http://localhost:3002` | Marketplace origin, same use; must differ from the dashboard origin |
| `HOST`, `PORT` | `127.0.0.1`, `8080` | Listen address |
| `ORGANIZER_DIR`, `MARKETPLACE_DIR` | `apps/web/organizer/dist`, `apps/web/main/dist` | Built frontends |
| `FILES_DIR` | `$ORGANIZER_DATA_DIR/files` | Content-addressed file store |
| `TRUST_PROXY` | `false` | Trust the proxy's `X-Client-IP` for rate limits |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | empty | Both enable Google sign-in |
| `RESEND_API_KEY`, `MAIL_FROM` | empty | Verification and reset email; blank prints links to the server terminal |
| `CONTACT_EMAIL`, `CONTACT_PHONE`, `CONTACT_ADDRESS` | empty | Shown on the Contact page |

`GET /health` returns `200 ok` when the server can reach PostgreSQL, and
`GET /api/health` returns `{"ok":true}` for the same check. Startup waits up to
60 seconds for PostgreSQL, checking every two seconds.

### Command line

```powershell
cargo run --locked -p kemxtri-server -- create-owner --email owner@example.com --name "Shop Owner"
cargo run --locked -p kemxtri-server -- device-token console
```

`create-owner` creates a verified internal Owner and prints a generated password
once. `device-token` issues the Console sync token and revokes the previous token
with the same label.

### Accounts

Accounts, sessions and one-time links live in the `accounts` schema, owned by the
server login. Passwords use scrypt. Browsers get an `HttpOnly`, `SameSite=Lax`
session cookie, named per site (`__Host-kemxtri-organizer` over HTTPS,
`kemxtri-organizer` on plain-HTTP development origins; `-marketplace` for the
marketplace), so the two sites never share a session. A sign-in request without an `Origin` header, as sent by
Console and Studio, receives a bearer `token` in the JSON body instead. Public
signup creates organizers on the dashboard and attendees on the marketplace, and
sends a verification link. In a browser an account signs in only on its own site; native apps (no `Origin`) can sign in with any account. Internal
accounts are created only with `create-owner` for now. `GET /api/sites` returns
both public origins.

Cookie-authenticated writes must send the `Origin` of the site they came from. The RPC
endpoint accepts bearer tokens only.

If an earlier build created Better Auth accounts in the `auth` schema, run
[import-legacy-accounts.sql](../../../../deploy/postgres/import-legacy-accounts.sql)
once as the database administrator after the server has started.

For scratch verification, create databases named `kemxtri_scratch_*`, give
`kemxtri_server` CREATE on the database and the `public` schema, and drop the
scratch databases after use. The server builds on Rust 1.92. Use Rust 1.93 or
later for the pinned Specta generator.

## Commands

Send `POST /api/v1/rpc/<command>` with a camelCase JSON arguments object and an
`Authorization: Bearer <token>` header. The request limit is 25 MiB and the HTTP
deadline is 30 seconds. Errors use `CommandError` with `kind`, `message`,
localized `text`, and `field` for input errors.

| Access | Allowed callers |
| --- | --- |
| Public | Anyone |
| Signed | Any active account |
| Internal | KEMXTRI internal accounts |
| Owner | Internal accounts with the Owner role |

`app_info` is public and returns `apiVersion` and `serverTimeMs`.
`whoami` requires a session and returns `userId`, `kind`, `role`, `name` and
`email`. Disabled accounts and missing, expired or revoked sessions receive
`401 error.auth.signedOut`. A signed-in caller without the required access
receives `403 error.auth.forbidden`.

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
`finance`, `studio`, `organizer` and `users`.

A successful write publishes its declared topics after commit as the server
releases the RPC response body. A response replay never publishes again. Clients
process RPC replies and SSE notifications independently on their respective
connections. In the TypeScript client, `subscribe` retries with 3-to-30-second
backoff. Invalidate the relevant data in `onTopic` and refresh all subscribed
data in `onReconnect` to include changes made during the gap.
