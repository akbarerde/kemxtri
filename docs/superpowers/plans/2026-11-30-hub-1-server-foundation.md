# Hub Stage 1 — Server and Data Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `kemxtri-server` runs on PostgreSQL with module migrations, authenticated RPC commands, idempotent writes, audit context and live events. The web app's Better Auth runs on the same PostgreSQL. A generated TypeScript client calls the server the way Console calls Tauri today.

**Architecture:**

- `apps/web/engine` becomes `apps/server` (`kemxtri-server`, Axum 0.8).
- A new crate `crates/pg` (`kemxtri-pg`) holds the pool, the transaction wrapper the module facades will use, and the per-module migration runner.
- RPC lives at `POST /api/v1/rpc/<command>`.
- `packages/api-client` is generated from the server's command registry.

**Tech Stack:**

- Rust 1.92: Axum 0.8, Tokio, `postgres` 0.19 + `r2d2_postgres`, specta (pinned as today).
- PostgreSQL 17 (Docker).
- Better Auth on `pg` (Node).
- TypeScript client on `fetch`.

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 1 of 6).

## Global Constraints

- No test files or test tooling in the repo. Verify with scratch scripts outside the repo.
- Never touch `%APPDATA%\KEMXTRI`.
- **Branches:**
  - Base branch `feat/hub` (created from `master` at the start of this stage).
  - Work branch `feat/hub-1-server` from `feat/hub`. Merge it into `feat/hub`, never into `master`. `master` keeps today's app until hub stage 6.
- **Local development database:**
  - `deploy/dev/compose.yaml` runs `postgres:17` bound to `127.0.0.1:5433`, with user/db `kemxtri` and password from `deploy/dev/.env` (git-ignored; `.env.example` committed).
  - Scratch databases are created as `kemxtri_scratch_<name>` and dropped after use.
- Only `kemxtri-server` writes business tables. Better Auth writes only schema `auth`.
- Money is whole Rupiah as `BIGINT`. Times are `BIGINT` Unix ms, as today.
- **Errors:** every error reaches clients as `CommandError { kind, message, text: { key, params }, field? }`, the shape of `apps/native/console/src/lib/ipc/errors.ts`. HTTP status by kind:

  | kind               | HTTP status |
  | ------------------ | ----------- |
  | Validation         | 422         |
  | NotFound           | 404         |
  | Conflict           | 409         |
  | Unauthorized       | 401         |
  | Forbidden          | 403         |
  | Database or Render | 500         |

- **Messages:** new message keys get English and Indonesian copy in the consuming app's `lib/i18n/{en,id}`. KEMXTRI is written in caps.
- **Secrets:** never committed. `DATABASE_URL`, `BETTER_AUTH_SECRET` and similar are env only.
- **Gate:** `pnpm check` must be green. `pnpm check` must not need a running database: the server's queries are plain strings, not compile-time checked.

## Review Focus

- **The database is down when the server starts, or drops mid-request.** Start retries every 2 s for 60 s and then exits non-zero. A request answers 500 `error.database`, and the pool recovers when the database returns. → Task 2 check.
- **The same write sent twice with one `Idempotency-Key`**, for example after a timeout. The second call returns the first result without running again, even when both arrive together. → Task 3 check.
- **An expired, revoked or malformed session token, or none.** Every RPC except `app_info` returns 401 `error.auth.signedOut`. An organizer token on an internal-only command returns 403 `error.auth.forbidden`. → Task 4 check.
- **Data written by a newer server.** A module's applied version above the code's last step stops the server with `error.newerData` and changes nothing, as `DbError::NewerData` does today. → Task 2 check.
- **A client whose event stream drops** (sleep, Wi-Fi change). It reconnects, and it invalidates everything once on reconnect, so no change is missed. → Task 5 check.

---

### Task 1: The server crate

**Files:**

- Move `apps/web/engine` → `apps/server`. Package `kemxtri-portal-engine` → `kemxtri-server`; update `Cargo.toml` workspace members, `deploy/portal/engine.Dockerfile` → `deploy/portal/server.Dockerfile`, `compose.yaml` service `engine` → `server`, and `apps/web/main/src/server/engine.ts` (`ENGINE_URL` → `SERVER_URL`, default `http://server:8080`).
- `apps/server/src/config.rs`: `Config::from_env() -> Result<Config, String>`. Fields:
  - `port: u16` (`PORT`, default 8080);
  - `database_url: String` (`DATABASE_URL`, required);
  - `files_dir: PathBuf` (`FILES_DIR`, default `/data/files`);
  - `public_origin: String` (`PUBLIC_ORIGIN`).
- `apps/server/src/main.rs`: router `/health` (200 `ok`) and the existing `/price/*` routes, unchanged in behaviour.

- [ ] **Step 1:** Implement, run clippy, and `pnpm portal:types` still writes the same file.
- [ ] **Step 2:** Scratch:
  - `cargo run -p kemxtri-server` with `DATABASE_URL` unset → exits with "DATABASE_URL is required";
  - set → `/health` 200;
  - the `/price/quote` scratch case from portal stage 1 gives the same body.
- [ ] **Step 3:** Commit `refactor(server): engine becomes kemxtri-server`.

### Task 2: PostgreSQL, pool and module migrations

**Files:**

- `deploy/dev/compose.yaml`, `deploy/dev/.env.example`. Root script `"hub:db": "docker compose -f deploy/dev/compose.yaml up -d"`.
- `deploy/portal/compose.yaml`: service `postgres` (`postgres:17`, volume `pgdata`, no `ports`, healthcheck `pg_isready`). `server` and `web` depend on it being healthy.
- New crate `crates/pg` (`kemxtri-pg`):
  - `pub struct Pool` wrapping `r2d2::Pool<PostgresConnectionManager<NoTls>>`; `Pool::connect(url: &str) -> Result<Pool, DbError>` (max 16 connections, connect timeout 5 s).
  - `pub struct Tx<'a>`: `RefCell<postgres::Transaction<'a>>`. Methods taking `&self`:
    - `execute(&self, sql: &str, params: &[&(dyn ToSql + Sync)]) -> Result<u64, postgres::Error>`;
    - `query(...) -> Result<Vec<Row>, _>`, `query_opt(...) -> Result<Option<Row>, _>`, `query_one(...)`;
    - `batch(&self, sql: &str)`;
    - `atomically<T, E: From<postgres::Error>>(&self, name: &str, f: impl FnOnce() -> Result<T, E>) -> Result<T, E>`, using `SAVEPOINT`/`RELEASE`/`ROLLBACK TO` exactly like today's `SqlitePartners::atomically`.

    Facades in stage 2 take `&'a Tx<'b>`, so several facades share one transaction.

  - `pub async fn run<T: Send + 'static>(pool: &Pool, f: impl FnOnce(&Tx) -> Result<T, CommandError> + Send + 'static) -> Result<T, CommandError>`: runs on `spawn_blocking`, then `BEGIN` → `f` → `COMMIT`, with `ROLLBACK` on `Err`.

    `CommandError` moves from `apps/native/console/src-tauri/src/error.rs` to `kemxtri-pg::error`. Add kinds `Unauthorized` and `Forbidden`. Console keeps a re-export so its code still compiles.

  - `pub struct ModuleMigrations { module: &'static str, schema: &'static str, steps: &'static [(u32, &'static str)] }`.
  - `pub fn migrate(pool: &Pool, modules: &[ModuleMigrations]) -> Result<Vec<AppliedMigration>, DbError>`:
    - table `public.schema_migrations(module TEXT, version INT, applied_at_ms BIGINT, PRIMARY KEY(module, version))`;
    - each module's steps run in its own transaction after `CREATE SCHEMA IF NOT EXISTS <schema>`;
    - out-of-order versions raise `InvalidMigrationOrder`; an applied version above the last step raises `NewerData`;
    - one advisory lock (`pg_advisory_xact_lock(4207)`) serializes concurrent server starts.
  - `SYSTEM_MIGRATIONS` (schema `system`):
    - `system.settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)`;
    - `system.idempotency(key TEXT, user_id TEXT, command TEXT, status INT, body JSONB, created_at_ms BIGINT, PRIMARY KEY(user_id, key))`.
- `apps/server/src/main.rs`:
  - connect with retry (every 2 s for 60 s);
  - `migrate`;
  - hourly `DELETE FROM system.idempotency WHERE created_at_ms < now - 7 days`.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch on `kemxtri_scratch_mig`:
  - first start applies `system` v1, the second start applies nothing;
  - set `system` to version 9 by hand → start fails with `NewerData`, and the tables are unchanged;
  - stop Docker postgres during start → retries, then exits 1 after 60 s;
  - stop it while the server runs → a request returns 500 `error.database`; start it → the next request succeeds.
- [ ] **Step 3:** Commit `feat(server): PostgreSQL pool and module migrations`.

### Task 3: RPC, idempotency and audit context

**Files:**

- `apps/server/src/rpc/mod.rs`:
  - `pub struct Actor { user_id: String, kind: UserKind, role: Option<Role>, device_id: Option<String> }`, with `enum UserKind { Internal, Organizer, OrganizerStaff, Attendee }` and `enum Role { Owner, Staff }`;
  - `pub enum Access { Public, Signed, Internal, Owner }`;
  - registry macro `commands![ (name, Access, handler), ... ]` building `HashMap<&'static str, Command>`, where handler is `fn(&Actor, &Tx, serde_json::Value, &Clock) -> Result<serde_json::Value, CommandError>`. Arguments deserialize from a camelCase object with the same names Tauri used (`{ id, input }`).
- `apps/server/src/rpc/http.rs`: `POST /api/v1/rpc/:command`.
  - Unknown command → 404 `error.rpc.unknown`.
  - Access is checked before the handler runs.
  - With `Idempotency-Key` (1–100 chars):
    - look up `(user_id, key)` → return the stored status and body;
    - otherwise run, and insert the result in the same transaction. A concurrent duplicate waits on the primary key and then returns the stored result (`INSERT … ON CONFLICT DO NOTHING`, re-select).
  - Request body limit 25 MB, timeout 30 s.
- `system` commands:
  - `app_info` (Public) → `{ apiVersion: 1, serverTimeMs }`;
  - `whoami` (Signed) → `{ userId, kind, role, name, email }`.
- Audit convention, applied from stage 2: every module table gets `changed_by TEXT NOT NULL` and `changed_at_ms BIGINT NOT NULL`. Write it down in `apps/server/README.md` together with the `version` rule: editable records carry `version BIGINT NOT NULL DEFAULT 1`; saves send `expectedVersion`; a mismatch returns Conflict `error.conflict`.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch with a temporary `debug_counter` command (Internal, increments a scratch table; removed before commit):
  - the same key twice, and concurrently ×10 → counter +1, all identical bodies;
  - a different key → +1;
  - `app_info` without auth → 200.
- [ ] **Step 3:** Commit `feat(server): RPC commands with idempotency`.

### Task 4: One account system

**Files:**

- `apps/web/main/src/server/auth.ts`:
  - Better Auth on `new Pool({ connectionString: DATABASE_URL, options: "-c search_path=auth" })`; `getMigrations` creates its tables in `auth`;
  - add the `bearer()` plugin;
  - `user.additionalFields`:
    - `kind` (`"internal" | "organizer" | "organizerStaff" | "attendee"`, default `"organizer"`, `input: false`);
    - `role` (`"owner" | "staff" | null`, `input: false`);
    - `disabled` (boolean, default false, `input: false`).
  - Sign-up through the public site always creates `organizer`.
  - Check the current Better Auth docs (Context7) for the PostgreSQL adapter and the bearer plugin, and follow them where they differ.
- `apps/web/main/src/server/db/`: the stage 1 portal SQLite stays for its non-auth tables until hub stage 5. Only auth moves now.
- `apps/web/main/src/cli.ts` (bundled to `dist/cli.js`): `create-owner --email <e> --name <n>` creates an internal Owner with a random password, prints it once, and marks the email verified. Document it in `deploy/portal/README.md`: `docker compose exec web node dist/cli.js create-owner …`.
- `apps/server/src/auth.rs`: `pub fn actor(tx: &Tx, bearer: &str, device_id: Option<&str>) -> Result<Actor, CommandError>`:
  - read `auth.session` joined to `auth.user`, matching the token exactly as Better Auth stores it (verify the bearer format against the docs: signed token vs raw);
  - require `expires_at > now()` and `disabled = false`;
  - `X-Device-Id` is a UUID, otherwise ignored.

  The server's PostgreSQL role may only `SELECT` on `auth` (grant in a `system` migration step).

- [ ] **Step 1:** Implement; typecheck, lint, build (web) and clippy.
- [ ] **Step 2:** Scratch:
  - an organizer signs up on the site → `whoami` with its bearer token → kind organizer;
  - an internal-only command → 403;
  - `create-owner` → sign in → `whoami` role owner;
  - sign out → 401;
  - edit `expires_at` into the past → 401;
  - `disabled = true` → 401;
  - garbage token → 401.
- [ ] **Step 3:** Commit `feat(auth): one account system on PostgreSQL`.

### Task 5: Live events

**Files:**

- `apps/server/src/events.rs`:
  - `pub struct Events(tokio::sync::broadcast::Sender<Topic>)`, where `Topic` is a module name (`"partners"`, `"inventory"`, `"sales"`, `"purchasing"`, `"finance"`, `"studio"`, `"portal"`, `"users"`);
  - handlers declare the topics they change in the registry;
  - `rpc/http.rs` publishes them **after** commit.
- `GET /api/v1/events` (Signed): SSE, `event: changed` + `data: {"topic":"sales"}`, a comment heartbeat every 25 s, and `retry: 3000`.
- `packages/api-client/src/events.ts`: `subscribe({ onTopic, onReconnect }) → () => void`, with reconnect and backoff (3 s, then up to 30 s). `onReconnect` fires after any gap.

- [ ] **Step 1:** Implement, clippy, typecheck.
- [ ] **Step 2:** Scratch (Node script): subscribe, call a write → topic arrives after the response; kill the server for 10 s → reconnect + `onReconnect`; a write while disconnected is covered by `onReconnect`.
- [ ] **Step 3:** Commit `feat(server): live change events`.

### Task 6: Generated TypeScript client

**Files:**

- Each command handler gets a typed signature through a `#[rpc]` attribute or macro: arguments struct + return type, both `specta::Type`.
- `apps/server/examples/client.rs` (`pnpm api:client`) writes `packages/api-client/src/commands.gen.ts`: every type, plus `export const api = { appInfo: () => call<AppInfo>("app_info", {}), … }`. Method names are camelCase of the command name. Arguments are positional in the declared order, as in `apps/native/console/src/lib/ipc/bindings.ts`.
- `packages/api-client/src/http.ts`:
  - `configure({ baseUrl, getToken: () => string | null, deviceId: string, onSignedOut: () => void })`;
  - `call<T>(command, args, { idempotencyKey? })`, with timeout 30 s;
  - non-2xx bodies are thrown as `CommandError`; network failure becomes `CommandError { kind: "Database", text: { key: "error.offline" } }`;
  - 401 → `onSignedOut`.
- `packages/api-client/package.json` (`@workspace/api-client`), exports `.`.

- [ ] **Step 1:** Implement, `pnpm api:client`, typecheck, lint.
- [ ] **Step 2:** Scratch: a Node script imports the built client → `api.appInfo()` works, `api.whoami()` without a token → `onSignedOut` called; regenerating changes nothing (stable output).
- [ ] **Step 3:** Commit `feat(api-client): generated client for the server`.

### Task 7: Docs and gate

- [ ] **Step 1:** `apps/server/README.md` covers commands, access, idempotency, version/conflict, audit columns, topics and local dev (`pnpm hub:db`). Add a root README section and a spec Status line ("Hub stage 1 built").
- [ ] **Step 2:** `pnpm check`. Expected: green, with no database running.
- [ ] **Step 3:** Whole-branch review + fix pass, then merge `feat/hub-1-server` into `feat/hub`.
