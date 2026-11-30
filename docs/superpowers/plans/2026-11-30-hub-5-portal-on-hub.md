# Hub Stage 5 — Organizer Data on PostgreSQL Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Revised 2026-11-30 after hub stage 1** (see the spec's Part B "Revision after stage 1"). The web app has no TypeScript server any more: the Organizer dashboard (`apps/web/organizer`) calls `kemxtri-server` directly, and accounts are already in PostgreSQL. This stage now moves the server's own organizer SQLite into PostgreSQL and retires the device-token sync. The file name is kept so links stay valid.

**Goal:** Organizer profiles and published price tables live in PostgreSQL. The server keeps no SQLite file. Console publishes prices through RPC. Every portal stage 1 feature works as before in the Organizer dashboard, and the device token and Console ↔ organizer sync are gone.

**Architecture:**

- **`crates/modules/organizer`** (on PostgreSQL since stage 2 Task 6, schema `organizer`) gains profiles and becomes the only store for price tables (drafts and published versions).
- **The dashboard routes** in `apps/web/main/services/src/organizer/web.rs` (`/api/organizer/profile`, `/prices`, `/quote`, `/language`, `/contact`) keep their paths, bodies and cookie auth, and read and write PostgreSQL through the module.
- **Removed:**
  - the server's organizer SQLite (`organizer.rs` `open`/`initialize`, `organizer/sql/`);
  - the `devices` table and `device-token` subcommand;
  - `/api/console/*` (replaced by a 410), and `organizer/archives.rs` with its daily SQLite snapshot. Backups move to PostgreSQL dumps in stage 6.

**Tech Stack:** as hub stages 1–4.

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 5 of 6). **Builds on:** hub stages 1–4 (merged into `feat/hub`) and portal stage 1.

## Global Constraints

- **Inherited:** everything in hub stages 1–4's Global Constraints applies.
- **Branch:** `feat/hub-5-organizer` from `feat/hub`. Merge into `feat/hub`.
- **Dashboard behaviour is unchanged:**
  - pages, copy, validation messages and redirects stay as in portal stage 1;
  - prices still come from the latest published table;
  - quotes are still computed by `kemxtri-organizer-core`.
- **Access:**
  - Dashboard routes keep cookie sessions with the `Origin` check from stage 1.
  - The profile always belongs to the session's user. No route or command takes a user id.
  - New RPC price commands are `Access::Owner` (publish) and `Access::Internal` (draft, read).
- **Price versions:** the server assigns price table versions itself, so Console no longer numbers versions or keeps an outbox. This replaces portal stage 1's 409/renumber logic.
- **Data folder:** `ORGANIZER_DATA_DIR` is replaced by `DATA_DIR`, which holds `files/` (the file store, `FILES_DIR` default) and, from stage 6, `backups/`. Update env examples, compose and docs. Portal stage 1 was never deployed, so no SQLite data is migrated.

## Review Focus

- **An organizer's session is used with another organizer's data.** The profile comes from the session's user only. → Task 1 check.
- **A sign-up, then the first visit to Account.** The profile row is created lazily on the first profile read or save, so the organizer is never stuck without a profile. → Task 1 check.
- **Two Console users publish prices at the same moment.** Versions are consecutive, and the newer one wins. The dashboard shows the higher version. → Task 3 check.
- **Old Console builds that still have the device-token sync.** `/api/console/*` returns 410 with `error.organizer.updateConsole`, never 500. → Task 2 check.
- **PostgreSQL is briefly down while an organizer browses.** The Products page shows "Prices are unavailable. Try again later." (existing copy), and Account shows the existing error page, never a crash. → Task 2 check.

---

### Task 1: Profiles on PostgreSQL

**Files:**

- `crates/modules/organizer`:
  - step 2: `organizer.profiles(user_id TEXT PRIMARY KEY REFERENCES accounts.users(id) ON DELETE CASCADE, name, contact_person, phone, address, city, postal_code, tax_id, language, updated_at_ms, version, changed_by, changed_at_ms)` (today's SQLite `profiles` columns);
  - `Organizer::profile(user_id)`, which creates an empty row when it is missing;
  - `Organizer::save_profile(user_id, input, expected_version)`, with the validation that `organizer/web.rs` applies today and the same message keys.
- `organizer/web.rs`: `profile`, `save_profile`, `language` and `set_language` use the module on the pool (`kemxtri_postgres::run`).

- [ ] **Step 1:** Implement, clippy, typecheck, lint, build.
- [ ] **Step 2:** Scratch:
  - sign up → verify → open Account → an empty profile is created; save → reload → saved;
  - a 3-digit postal code → the same message as portal stage 1;
  - organizer A's cookie can read and write only A's profile (there's no parameter for another user).
- [ ] **Step 3:** Commit `feat(organizer): profiles on PostgreSQL`.

### Task 2: Prices from PostgreSQL; remove the organizer SQLite and device sync

**Files:**

- `organizer/web.rs`: `/api/organizer/prices` reads the latest published table from `organizer.price_tables` (the `kemxtri-organizer` module, on PostgreSQL since stage 2), and `/api/organizer/quote` uses it, with the same bodies as today.
- `organizer.rs`:
  - delete `open`, `initialize`, `create_device`, `ping`, `publish`, `latest` over SQLite, and `organizer/sql/`;
  - delete `organizer/archives.rs` and its daily snapshot task;
  - replace every `/api/console/*` route with one catch-all that answers 410 `{ key: "error.organizer.updateConsole" }`.
- `main.rs`: drop the `device-token` subcommand.
- `config.rs`: `DATA_DIR` in place of `ORGANIZER_DATA_DIR` (Global Constraints). Remove the `rusqlite` dependency from `kemxtri-server` if nothing else uses it (the stage 2 import still does; keep it there).
- Docs and env: `apps/web/main/services/README.md`, `deploy/dev/.env.example`, `deploy/prod/.env.example`, `deploy/prod/compose.yaml`, `deploy/prod/README.md`.

- [ ] **Step 1:** Implement, clippy, typecheck, lint, build.
- [ ] **Step 2:** Scratch:
  - publish a table through RPC (Task 3's command, or a scratch insert) → the Products page and calculator show the same prices and totals as portal stage 1 for the same table (Rp3.300.000 before PPN, Rp3.663.000 total case);
  - stop PostgreSQL → "Prices are unavailable", Account shows the error page; start it → both recover;
  - `GET /api/console/ping` with an old device token → 410 `error.organizer.updateConsole`.
- [ ] **Step 3:** Commit `feat(organizer): organizer data on PostgreSQL`.

### Task 3: Console publishes prices through RPC

**Files:**

- Server organizer module and `rpc/organizer.rs`:
  - stage 2 already added `organizer_price_draft`, `save_organizer_price_draft` (Access::Internal) and `publish_organizer_prices` (Access::Owner, `version = published + 1`), topic `organizer`; reuse them, and check that two concurrent publishes give n+1 and n+2;
  - `waiting_to_send` stays false (drop it from the DTO if Console no longer reads it).
- Console:
  - `features/organizer/prices-page.tsx` uses `api`;
  - remove Settings → Organizer (server URL + device token), the organizer sync loop (`workflows/organizer/*` remnants), the backup pull of organizer archives (`organizer-backups`), and the `portal_*` local tables' use;
  - the "Published v<n>" badge reads the server.
- Remove the device-token concept everywhere (grep `device token`, `deviceToken`, `portal_settings`, `devices`).

- [ ] **Step 1:** Implement, `pnpm api:client`, `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** CDP + scratch:
  - publish from Console → the dashboard shows the new prices within one page load;
  - two Console users publish at the same time → versions n+1 and n+2, and the dashboard shows n+2;
  - Staff can't publish (button hidden; RPC 403).
- [ ] **Step 3:** Commit `feat(console): publish organizer prices through RPC`.

### Task 4: Docs, gate, merge

- [ ] **Step 1:** Update:
  - the organizer portal spec's Status line (sync replaced by the hub);
  - the header of the earlier portal plans 2–5: "Superseded — to be rewritten as hub project 2";
  - `deploy/prod/README.md` (no device token; `DATA_DIR`);
  - the README.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Whole-branch review + fix pass, then merge into `feat/hub`.
