# Portal Stage 1 — Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A private, deployed KEMXTRI for Organizers site with public pages, organizer accounts and a price list, and a KEMXTRI Console that is paired with it: Console publishes the price table, pings the server and pulls nightly backups.

**Architecture:** `apps/web/main` (TanStack Start on Node) owns the server database (`node:sqlite`), Better Auth and the HTTP API. The new internal Rust service `apps/web/engine` (Axum) runs shared Rust code; in this stage it only prices. The pure crate `kemxtri-portal-core` holds the price table, the pricing function and the Console↔server protocol types, from which TypeScript types are generated. On the Console side, the `kemxtri-portal` module stores the portal settings and price tables. A sync loop in `src-tauri` connects out over HTTPS. Docker Compose (Caddy, web, engine) runs on a Hostinger VPS and is deployed by one command.

**Tech Stack:** Rust 2024 (serde, specta, axum, tokio, ureq), TanStack Start + Router, React 19, Better Auth, `node:sqlite`, zod, Resend (HTTP API), Docker Compose, Caddy, Tauri 2 + tauri-specta.

**Spec:** `docs/superpowers/specs/2026-11-30-organizer-portal-design.md` (stage 1 of 5).

## Global Constraints

- No `*.test.*`, test crates, `#[cfg(test)]` or test tooling in the repo. Verify with:
  - scratch scripts outside the repo (Node `.mjs` using `fetch`; Rust scratch crate with path deps, a copied `Cargo.lock` and a shared `CARGO_TARGET_DIR`);
  - Console via CDP on a scratch data folder (`KEMXTRI_DATA_DIR=<scratch>`, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333`, vite on 3000 or a scratch config on 3002);
  - the web app on a scratch `PORTAL_DATA_DIR`.
- Never touch `%APPDATA%\KEMXTRI` while developing. Work in a git worktree on branch `feat/portal-1-foundation` from master.
- Before merging a Console migration, copy the real DB to `%APPDATA%\KEMXTRI-portal-backup\kemxtri-before-portal-1-<date>.db`. Migrations applied to the real DB are frozen.
- Console module rule: every table starts with `portal_`, and crates never read other modules' tables. DTOs have no `i64`/`u64` (timestamps `f64`, ids `String`).
- Every Console string lives in `apps/native/console/src/lib/i18n/{en,id}/portal.ts`, and every Rust message key in en+id `errors.ts`.
- Web strings live in `apps/web/main/src/lib/i18n/{en,id}/*.ts`. `en` is the key source, and **Indonesian is the default** for visitors.
- KEMXTRI is written in caps. The logo and mark come only from `KemxtriLogo`/`KemxtriMark`. Use design tokens only (`docs/DESIGN.md`), never raw Tailwind colors.
- JS versions come from the pnpm `catalog:`, and Rust crates from root `[workspace.dependencies]`. No database library on the server besides `node:sqlite` (Better Auth uses it directly).
- Portal money is **whole Rupiah**: prices and add-ons are integers, and PPN = `floor(subtotal × rate_bp / 10000)`. Protocol money fields are `f64` holding integers.
- Secrets live only in `.env` files (gitignored by `.env*`). `deploy/portal/.env.example` lists every variable.
- Console must work exactly as before when the portal isn't configured or the network is down.
- Bash heredocs collapse backslashes: write files containing `\` with the Write tool.
- Gate: `pnpm check` green, then merge into `master` with `git fetch . feat/portal-1-foundation:master` (fast-forward), then restart the user's dev app.

## Review Focus

- **Wrong or revoked device token, or the server is unreachable.** Settings → Portal shows "Not connected" with the reason, the sync loop backs off, and nothing else in Console changes or blocks. → Task 7 check.
- **A price table edited while offline.** Publish waits in the outbox and is sent once, in order, when the server is reachable again. The server keeps only the highest version. → Task 7 check.
- **Sign-up with an email that already exists** (also differing only by case, or already registered via Google). One account per email, no enumeration beyond Better Auth's default, and Google sign-in links to the verified email account. → Task 3 check.
- **Quantity on a tier boundary** (exactly 1,000 when a tier starts at 1,000), below the minimum, or above the quote threshold. The tier price applies from its `min_qty`, below the minimum returns `belowMinimum`, and above the threshold returns `needs_quote: true`. → Task 1 check.
- **The server restarts during a nightly backup, or two Console PCs download at once.** A partial backup file is never listed (written as `.part` and renamed), and downloads are read-only. → Task 8 check.

---

### Task 1: `kemxtri-portal-core` (pricing + protocol types)

**Files:**

- Create: `crates/portal-core/Cargo.toml` (package `kemxtri-portal-core`; deps serde, specta, thiserror, kemxtri-kernel), `crates/portal-core/src/{lib.rs, price.rs, protocol.rs}`, `crates/portal-core/examples/typescript.rs`
- Modify: root `Cargo.toml` (`members`, `[workspace.dependencies] kemxtri-portal-core = { path = "crates/portal-core" }`)
- Modify: root `package.json` script `"portal:types": "cargo run -q -p kemxtri-portal-core --example typescript"`
- Generated (committed): `apps/web/main/src/server/protocol.gen.ts`

**Interfaces (produces):**

- `price.rs` (serde camelCase, specta `Type`):
  - `PriceTable { version: u32, materials: Vec<MaterialPrice>, qr_rp: u32, number_rp: u32, tax_rate_bp: Option<u32>, lead_days: u32, quote_above: u32, published_at_ms: f64 }`
  - `MaterialPrice { name: String, tiers: Vec<Tier>, minimum_qty: u32, grams_per_100: u32 }`
  - `Tier { min_qty: u32, price_rp: u32 }`
  - `PriceItem { material: String, quantity: u32, qr: bool, number: bool }`
  - `QuoteLine { unit_rp: f64, quantity: u32, amount_rp: f64 }`
  - `Quote { lines: Vec<QuoteLine>, shipping_rp: f64, subtotal_rp: f64, tax_rp: f64, total_rp: f64, needs_quote: bool }`
- `pub fn check_table(table: &PriceTable) -> Result<(), PriceError>`. Rules:
  - 1–20 materials, names 1–40 and unique ignoring case;
  - each material has 1–10 tiers with strictly ascending `min_qty`, the first `min_qty` = 1;
  - `minimum_qty` 1–100,000; `grams_per_100` 1–100,000;
  - `tax_rate_bp` ≤ 10000; `lead_days` 0–60; `quote_above` 1–100,000.
- `pub fn price_order(table: &PriceTable, items: &[PriceItem], shipping_rp: i64) -> Result<Quote, PriceError>`:
  - each item's tier = the tier with the largest `min_qty ≤ quantity`, and all of the item's pieces use it (spec decision 15);
  - `unit = tier + (qr ? qr_rp : 0) + (number ? number_rp : 0)`;
  - `amount = unit × quantity`, in i64;
  - `subtotal = Σ amounts + shipping`;
  - `tax = floor(subtotal × rate / 10000)`;
  - `needs_quote` = any quantity > `quote_above`.
- `pub enum PriceError { UnknownMaterial { item: u32 }, BelowMinimum { item: u32, minimum: u32 }, Quantity { item: u32 }, Table { field: &'static str }, TooLarge }`. Each maps to a message key: `error.portal.unknownMaterial`, `error.portal.belowMinimum {minimum}`, `error.portal.quantity`, `error.portal.priceTable {field}`, `error.portal.tooLarge`. Quantity must be 1–100,000.
- `protocol.rs`:
  - `Ping { server_time_ms: f64, price_version: Option<u32> }`
  - `PublishPrices { table: PriceTable }`
  - `BackupInfo { name: String, size: f64, created_at_ms: f64 }`
  - `FileInfo { sha256: String, ext: String, size: f64 }`
- `examples/typescript.rs` exports every protocol + price type with `specta-typescript` (the same version as the Console bindings) to `apps/web/main/src/server/protocol.gen.ts`, with a header comment "Generated by `pnpm portal:types`; do not edit."

- [ ] **Step 1:** Implement the crate. Make it pure: no IO and no rusqlite.
- [ ] **Step 2:** `cargo clippy -p kemxtri-portal-core --all-targets -- -D warnings`. Expected: clean.
- [ ] **Step 3:** Scratch crate check. Use a table with material "Tyvek® Paper", tiers `[{1, 3000}, {1000, 2500}]`, minimum 100, qr 500, number 300, tax 1100 and quote_above 50000:
  - one item `{qty 1000, qr, number}` → unit 3300, amount 3,300,000;
  - `{qty 999, qr}` → unit 3500;
  - adding shipping 17,000 to the first case gives subtotal 3,317,000 and tax `floor(364,870)` = 364,870, total 3,681,870;
  - `{qty 99}` → `BelowMinimum { item: 0, minimum: 100 }`;
  - `{qty 50001}` → `needs_quote: true`;
  - a table whose first tier starts at 2 → `Table { field: "tiers" }`.
- [ ] **Step 4:** `pnpm portal:types`. Expected: `protocol.gen.ts` contains `PriceTable`, `Quote`, `Ping`.
- [ ] **Step 5:** Commit `feat(portal): pricing and protocol core`.

### Task 2: Web foundation — server DB, env, i18n, shell, public pages

**Files:**

- Move: `apps/native/console/src/lib/i18n/translator.ts` → `packages/ui/src/lib/translator.ts`. The Console file becomes `export * from "@workspace/ui/lib/translator"`, so Console behavior is unchanged.
- Create in `apps/web/main/src/`:
  - `server/env.ts`: zod-parsed `process.env`; required `PORTAL_DATA_DIR`, `PORTAL_ORIGIN`, `BETTER_AUTH_SECRET`, `ENGINE_URL`; optional `GOOGLE_CLIENT_ID/SECRET`, `RESEND_API_KEY`, `MAIL_FROM`.
  - `server/db/index.ts`: one `DatabaseSync` at `${PORTAL_DATA_DIR}/portal.db`, `PRAGMA journal_mode=WAL; foreign_keys=ON; busy_timeout=5000`.
  - `server/db/migrations.ts`: numbered steps in table `schema_migrations(version)`, run once at startup before Better Auth's `getMigrations(auth.options).runMigrations()`.
  - `lib/i18n/{index.ts, en.ts, id.ts, en/*.ts, id/*.ts}`: same API as Console (`useT()`, `t.count`, `t.date`, plurals). The language comes from cookie `lang` (`id` default), and `<html lang>` follows it.
  - `components/{site-header.tsx, site-footer.tsx, language-switch.tsx}`.
  - `routes/{index.tsx, products.tsx, how-to-order.tsx, faq.tsx, terms.tsx, privacy.tsx, contact.tsx, api/health.ts}`.
- Modify: `apps/web/main/package.json`: add `better-auth`, `zod`, `@tanstack/react-query` from the catalog (add `better-auth` to the catalog) and a `start` script `srvx --prod -s ../client dist/server/server.js` (`srvx` in the catalog). `routes/__root.tsx` gets the shell; `public/robots.txt` becomes `Disallow: /` (launch is a later user decision).

**Interfaces (produces):** `db()` returns the `DatabaseSync`; `migrate(steps: ReadonlyArray<readonly [number, string]>)`; `getLanguage()` server fn; `GET /api/health` → `200 {"ok":true}` once migrations have run.

- [ ] **Step 1:** Implement the files above. For the public pages:
  - Home keeps today's three steps, and the primary button links to sign-up.
  - Products lists materials and tiers from the newest price table (Task 5 fills it; until then it shows "Prices coming soon").
  - Terms, Privacy, Contact and the refund wording are drafted in both languages. Each is marked in the file header as **draft for the user's review**. The contact details come from env `CONTACT_*` until the shop provides them.
- [ ] **Step 2:** `pnpm --filter main typecheck && pnpm --filter main lint && pnpm --filter main build`. Expected: clean. Then `pnpm --filter console typecheck` (translator move).
- [ ] **Step 3:** Scratch check with `PORTAL_DATA_DIR=<scratch> pnpm --filter main dev`:
  - `GET /api/health` → 200 and `portal.db` is created;
  - `GET /` without a cookie renders `<html lang="id">`;
  - with `lang=en` it renders `lang="en"`.
  - Screenshots at 390 px and 1280 px, light and dark.
- [ ] **Step 4:** Commit `feat(portal): web shell, server database and public pages`.

### Task 3: Organizer accounts (Better Auth + Resend)

**Files:**

- Create in `apps/web/main/src/`:
  - `server/auth.ts` (`betterAuth`):
    - `database: db()`;
    - `emailAndPassword: { enabled: true, requireEmailVerification: true, minPasswordLength: 8, sendResetPassword }`;
    - `emailVerification: { sendVerificationEmail, sendOnSignUp: true, autoSignInAfterVerification: true }`;
    - `socialProviders.google` only when its env is set;
    - `account.accountLinking: { enabled: true, trustedProviders: ["google"] }`;
    - `rateLimit: { enabled: true, storage: "database" }`;
    - plugins `[tanstackStartCookies()]` (last).
  - `server/mail.ts`: `sendMail({ to, subject, html, text })` posts to `https://api.resend.com/emails`. Without `RESEND_API_KEY` it logs the mail to stdout (dev).
  - `server/mail-templates.ts`: verify and reset, in ID and EN.
  - `server/session.ts`: `getSession`, `requireSession` server fns, as in the Better Auth TanStack guide.
  - `lib/auth-client.ts` (`createAuthClient`).
  - `routes/api/auth/$.ts`.
  - `routes/{sign-in.tsx, sign-up.tsx, verify-email.tsx, forgot-password.tsx, reset-password.tsx}`.
  - `routes/_account.tsx`: layout guard that redirects to `/sign-in?next=…`.
  - `routes/_account/account.tsx`.
- Migration step 1 (`server/db/migrations.ts`): `CREATE TABLE profiles (user_id TEXT PRIMARY KEY REFERENCES user(id) ON DELETE CASCADE, name TEXT NOT NULL, contact_person TEXT NOT NULL DEFAULT '', phone TEXT NOT NULL, address TEXT NOT NULL DEFAULT '', city TEXT NOT NULL DEFAULT '', postal_code TEXT NOT NULL DEFAULT '', tax_id TEXT NOT NULL DEFAULT '', language TEXT NOT NULL DEFAULT 'id' CHECK (language IN ('id','en')), updated_at_ms INTEGER NOT NULL) STRICT`.

**Interfaces (produces):** `requireSession()` returns `{ user: { id, email, name }, session }` or redirects. `getProfile()` and `saveProfile(input)` are server fns validated by zod with the Console Customer limits: name 1–80, contact 0–60, phone 1–30, address 0–240, city 0–60, postal code empty or 5 digits, tax ID 0–30. A profile is "complete" when name and phone are set; later stages require it before submitting an order.

- [ ] **Step 1:** Implement. The account page has billing details plus a language choice, which also sets the `lang` cookie.
- [ ] **Step 2:** Typecheck, lint, build. Expected: clean.
- [ ] **Step 3:** Scratch check against dev (mail logged to stdout):
  - sign up `a@example.com`;
  - signing in before verifying is refused;
  - the verify link from the log signs in;
  - signing up again with `A@Example.com` is refused;
  - forgot → reset → the old password fails and the new one works;
  - six wrong passwords in a row → rate-limited (429);
  - `/account` while signed out redirects to `/sign-in?next=%2Faccount`;
  - saving a profile with postal code `123` is refused.
- [ ] **Step 4:** Commit `feat(portal): organizer accounts`.

### Task 4: Engine service skeleton

**Files:**

- Create: `apps/web/engine/Cargo.toml` (package `kemxtri-portal-engine`, bin; deps axum, tokio (rt-multi-thread, macros, net, signal), serde_json, kemxtri-portal-core; add axum/tokio to `[workspace.dependencies]`) and `apps/web/engine/src/{main.rs, error.rs, price.rs}`
- Modify: root `Cargo.toml` members.

**Interfaces (produces):** listens on `ENGINE_PORT` (default 3101), on `0.0.0.0` inside Docker. Routes:

- `GET /health` → `{"ok":true}`;
- `POST /price/check` with `PriceTable` → 204;
- `POST /price` with `{ table: PriceTable, items: PriceItem[], shippingRp: number }` → `Quote`.

Errors → `422 { "key": "error.portal.…", "params": {…} }`. Request body limit 1 MB for JSON routes. Per-request timeout 10 s (tower `TimeoutLayer`).

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** `cargo clippy -p kemxtri-portal-engine -- -D warnings`. Expected: clean.
- [ ] **Step 3:** Scratch: `cargo run -p kemxtri-portal-engine`, then POST Task 1's cases. Expected: identical numbers, and `BelowMinimum` → 422 with key `error.portal.belowMinimum`.
- [ ] **Step 4:** Commit `feat(portal): engine service`.

### Task 5: Device token, Console API v1, price list on the site

**Files:**

- Migration step 2: `devices(id TEXT PRIMARY KEY, token_hash TEXT NOT NULL UNIQUE, label TEXT NOT NULL, created_at_ms INTEGER NOT NULL, last_seen_ms INTEGER)` and `price_tables(version INTEGER PRIMARY KEY, json TEXT NOT NULL, published_at_ms INTEGER NOT NULL)`, both `STRICT`.
- Create in `apps/web/main/`:
  - `scripts/device-token.ts` (run with `node scripts/device-token.ts <label>` in the container): prints a fresh 32-byte base64url token once, stores its SHA-256, and revokes older devices with the same label.
  - `src/server/console/auth.ts`: `requireDevice(request): Device`, which compares the hash in constant time and returns `401 {"error":"device"}` otherwise; it also updates `last_seen_ms`.
  - `src/routes/api/console/ping.ts` (`GET` → `Ping`).
  - `src/routes/api/console/prices.ts` (`POST` `PublishPrices` → 204). It validates via the engine `/price/check` and ignores a version ≤ the stored max (idempotent).
  - `src/server/prices.ts`: `latestPriceTable(): PriceTable | null`.
- Modify: `routes/products.tsx`. It renders each material's tiers (from 1, from 1,000 …) in whole Rupiah, the add-on surcharges, the PPN note, the lead time, and a calculator (material, quantity, add-ons). The calculator calls the server fn `quote(items)`, which calls engine `/price`.

**Interfaces (produces):** every `/api/console/*` handler starts with `requireDevice`. The engine client `server/engine.ts` exports `engine<T>(path: string, body: unknown): Promise<T>`, which POSTs JSON to `${ENGINE_URL}${path}` with a 10 s timeout and maps the `{ key, params }` errors from Task 4 to `EngineError`.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Typecheck, lint, build. Expected: clean.
- [ ] **Step 3:** Scratch check:
  - ping without a token → 401; with the token → 200 and `price_version: null`;
  - publish version 2, then version 1 → both 204, and the stored max is 2;
  - `/products` shows version 2's tiers;
  - the calculator for 1,000 pieces + QR + number shows Rp3.300.000 per Task 1's table (Indonesian formatting).
- [ ] **Step 4:** Commit `feat(portal): Console API, device tokens and price list`.

### Task 6: Console `kemxtri-portal` module

**Files:**

- Create: `crates/modules/portal/` with the layering of `crates/modules/partners` (`lib.rs`, `domain/`, `application/{dto,error,facade}.rs`, `infrastructure/{migrations,sqlite}.rs`); deps kemxtri-kernel, kemxtri-portal-core, rusqlite, serde, specta, thiserror.
- Modify: root `Cargo.toml`, `apps/native/console/src-tauri/Cargo.toml`, `src-tauri/src/db.rs` (`all_migrations()` entry after sales), `src-tauri/src/error.rs` (`From<PortalError>`).

**Interfaces (produces):**

- `MODULE = "portal"`. Migration step 1 creates:
  - `portal_settings` (single row `id = 1`): `server_url TEXT NOT NULL DEFAULT ''`, `token TEXT NOT NULL DEFAULT ''`, `enabled INTEGER NOT NULL DEFAULT 0`, `event_cursor INTEGER NOT NULL DEFAULT 0`, `last_sync_ms INTEGER`, `last_error TEXT NOT NULL DEFAULT ''`;
  - `portal_price_tables(version INTEGER PRIMARY KEY, json TEXT NOT NULL, state TEXT NOT NULL CHECK (state IN ('draft','published')), saved_at_ms INTEGER NOT NULL)`, holding at most one draft;
  - `portal_outbox(id INTEGER PRIMARY KEY AUTOINCREMENT, key TEXT NOT NULL UNIQUE, kind TEXT NOT NULL, body TEXT NOT NULL, created_at_ms INTEGER NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, last_error TEXT NOT NULL DEFAULT '')`.
- `Portal::new(conn, clock)` with:
  - `settings() -> PortalSettingsDto { server_url, has_token: bool, enabled, last_sync_ms: Option<f64>, last_error }` (the token never leaves Rust);
  - `save_settings(PortalSettingsInput { server_url, token: Option<String>, enabled })`: the URL must be `https://…` or `http://localhost…`, and `None` keeps the token;
  - `connection() -> Option<(String, String)>`;
  - `record_sync(ok: Result<(), String>)`;
  - `price_draft() -> PriceTable` (the newest published table, or a starter table with the Material items passed in by the caller);
  - `save_price_draft(PriceTable)` (runs `check_table`);
  - `publish_prices() -> u32` (draft → version = max+1, state published, enqueues outbox `publishPrices` with key `prices:<version>`);
  - `outbox_next() -> Option<OutboxItem>`, `outbox_done(id)`, `outbox_failed(id, error)`.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** `cargo clippy --workspace --all-targets -- -D warnings`. Expected: clean.
- [ ] **Step 3:** Scratch: Python runs step 1's SQL in memory. Inserting a second `draft` row must be prevented by the facade (draft upserts by state). Confirm `UNIQUE(key)` refuses a duplicate outbox key.
- [ ] **Step 4:** Commit `feat(portal): Console portal module`.

### Task 7: Console sync loop, Settings → Portal, Portal Prices page

**Files:**

- Create in `apps/native/console/src-tauri/src/`:
  - `workflows/portal/{mod.rs, client.rs, sync.rs}`:
    - `client.rs`: `ureq` 3 with rustls (add to the workspace deps), a 15 s timeout, `Authorization: Bearer`, `User-Agent: KEMXTRI-Console/<version>`;
    - `sync.rs`: `pub fn run_once(state: &AppState) -> Result<SyncReport, CommandError>` runs ping → drain the outbox in id order (stop at the first failure) → (Task 8) backups. It never holds the DB lock during HTTP.
  - `commands/portal.rs`: `portal_settings`, `save_portal_settings`, `test_portal_connection`, `sync_portal_now`, `portal_price_draft`, `save_portal_price_draft`, `publish_portal_prices`.
- Modify: `src-tauri/src/lib.rs` `setup`. Spawn a thread: every 30 s while enabled call `run_once`; after a failure back off 30 s → 60 s → … max 10 min; emit Tauri event `portal-sync` with the report.
- Modify: `ipc.rs`; regenerate bindings with `pnpm bindings`.
- Create in `apps/native/console/src/`:
  - `features/portal/{queries.ts, settings-section.tsx, prices-page.tsx, price-table-editor.tsx}`;
  - `routes/portal-prices.tsx`;
  - `lib/i18n/{en,id}/portal.ts` (registered in `en.ts`/`id.ts`).
- Modify: `routes/settings.tsx` (section `portal` after `company`), `components/nav-erp.tsx` (Sales → `nav.portalPrices` → `/portal-prices`), `lib/sidebar-tabs.ts` (ERP paths `/portal-prices`).

**Interfaces (produces):**

- `SyncReport { ok: bool, error: Option<MessageDto>, server_time_ms: Option<f64>, sent: u32 }`.
- The Settings → Portal section shows: server URL, token (password field; "Saved" when set), "Sync with the portal" switch, "Test connection", "Sync now", and status ("Connected · last sync 12:30" / "Not connected: <reason>").
- Portal Prices page:
  - a materials table limited to Inventory items in category Material (by name; a dropdown of the names; a material no longer in Inventory shows a warning but stays);
  - per material: tiers (min qty + price), minimum, grams per 100;
  - globals: QR, number, PPN (off / rate), lead days, quote threshold;
  - Save draft / Publish (shows "Published v3 · waiting to send" until the outbox drains).

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm bindings`, `pnpm --filter console exec vite build`, then typecheck + lint. Expected: clean.
- [ ] **Step 3:** CDP on scratch data against the local web dev server (`http://localhost:3001`):
  - a wrong token → "Not connected", and the Projects page still works;
  - the right token → "Connected";
  - edit prices while the web server is stopped, Publish → "waiting to send";
  - start the server → within 30 s the outbox is empty and `/products` shows the new version;
  - publish twice quickly → the server max is the newer version.
- [ ] **Step 4:** Commit `feat(portal): Console sync, settings and price table`.

### Task 8: Nightly backups pulled by Console

**Files:**

- Create: `apps/web/main/src/server/jobs.ts`. `startJobs()` is called once at server start and runs a minute ticker in `Asia/Jakarta` time. At 02:00 it does `VACUUM INTO '${PORTAL_DATA_DIR}/backups/portal-YYYY-MM-DD.db.part'`, renames to `.db`, and keeps the newest 14.
- Create:
  - `routes/api/console/backups.ts` (`GET` → `BackupInfo[]`, newest first);
  - `routes/api/console/backups.$name.ts` (streams the file; the name must match `^portal-\d{4}-\d{2}-\d{2}\.db$`);
  - `routes/api/console/files.ts` (`GET ?after=<sha>` → `FileInfo[]`, at most 500, ordered by sha);
  - `routes/api/console/files.$sha.ts` (streams `<sha>.<ext>`).
    The file store itself arrives in stage 2. In this stage the list is empty.
- Modify: `workflows/portal/sync.rs`. After the outbox, download the newest backup not yet present into `<data_dir>/portal-backups/` (`.part` + rename, keep 14), then mirror missing files into `<data_dir>/portal-backups/files/`. Downloads never hold the DB lock.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Gate commands for both apps. Expected: clean.
- [ ] **Step 3:** Scratch: set the job clock via env `PORTAL_JOBS_NOW=2026-12-01T02:00+07:00` (honored only when `NODE_ENV !== "production"`):
  - the backup appears; a leftover `.part` from a killed run isn't listed;
  - Console sync downloads it once; a second sync downloads nothing;
  - `GET backups/..%2Fportal.db` → 404.
- [ ] **Step 4:** Commit `feat(portal): nightly backups pulled by Console`.

### Task 9: VPS, Docker and one-command deploy

**Files:**

- Create in `deploy/portal/`:
  - `compose.yaml`:
    - `caddy:2` with ports 80/443 and volumes `caddy_data`, `caddy_config`;
    - `web` (build `web.Dockerfile`, env_file `.env`, volume `portal_data:/data`, `restart: unless-stopped`, healthcheck `GET /api/health`);
    - `engine` (build `engine.Dockerfile`, no published ports, volume `portal_data:/data:ro`, `mem_limit: 1g`, `cpus: 1.5`, `restart: unless-stopped`).
  - `Caddyfile`: `{$PORTAL_DOMAIN} { encode zstd gzip; reverse_proxy web:3001 }` plus security headers (HSTS, `X-Content-Type-Options`, `Referrer-Policy`).
  - `web.Dockerfile`: `node:26-slim`, corepack pnpm, `pnpm install --frozen-lockfile --filter main...`, build, `CMD pnpm --filter main start` on port 3001.
  - `engine.Dockerfile`: multi-stage `rust:1.92-slim` building `-p kemxtri-portal-engine --release` → `debian:stable-slim` runtime, non-root user.
  - `setup-vps.sh` (idempotent, run once as root on Ubuntu 24.04):
    - creates user `kemxtri` with the dev PC's public key;
    - SSH `PasswordAuthentication no`, `PermitRootLogin no`;
    - `ufw` allows 22/80/443;
    - `unattended-upgrades`;
    - Docker Engine + compose plugin;
    - `/opt/kemxtri/{src,deploy}`.
  - `deploy.mjs`:
    - refuses a dirty tree;
    - `git archive HEAD` | `ssh kemxtri@<host> "rm -rf /opt/kemxtri/src.new && mkdir … && tar -x"` → swap dirs;
    - `docker compose -f deploy/portal/compose.yaml --env-file /opt/kemxtri/.env up -d --build`;
    - polls `https://<domain>/api/health` for 120 s, then prints the deployed commit.
  - `.env.example` (every variable with a comment).
  - `README.md` (setup steps: buy domain → DNS A record → `setup-vps.sh` → `.env` → `pnpm portal:deploy` → `docker compose exec web node scripts/device-token.ts console` → paste into Console).
- Modify: root `package.json` (`"portal:deploy": "node deploy/portal/deploy.mjs"`). The host and domain come from `deploy/portal/.env.deploy` (`DEPLOY_HOST`, `PORTAL_DOMAIN`), which `.env*` already gitignores.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Local check without a VPS: `docker compose -f deploy/portal/compose.yaml up --build` with `PORTAL_DOMAIN=localhost` (if Docker Desktop is available on the dev PC; otherwise build both Dockerfiles in WSL). `https://localhost/api/health` → 200; the engine isn't reachable from the host. If neither Docker nor WSL is available, report it and leave this check to the first VPS deploy.
- [ ] **Step 3:** Commit `feat(portal): Docker Compose, VPS setup and deploy`.

### Task 10: Docs, gate, merge

- [ ] **Step 1:** Update `README.md`:
  - the web app paragraph (portal stage 1: accounts, prices, Console pairing);
  - scripts `portal:types` and `portal:deploy`;
  - the data folder table (`portal-backups\`).
    Mark spec stage 1 as built (a "Status" line under Stages).
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Whole-branch review by a fresh reviewer, one fix pass. Back up the real DB (Global Constraints), fast-forward master, restart the user's dev app (`Start-Process cmd /k "pnpm tauri dev"` in `apps/native/console`).
- [ ] **Step 4:** Tell the user what they need for the first deploy: domain, Hostinger KVM 2, Resend, and the Google OAuth client. Their own deploy is optional before stage 2.
