# Hub Stage 5 — Portal on the Hub Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The organizer portal from portal stage 1 runs on the hub. Profiles and price tables live in PostgreSQL behind `kemxtri-server`. The web app keeps no business tables. Console publishes prices directly. Every portal stage 1 feature works as before, and the device token and Console ↔ portal sync are gone.

**Architecture:**

- **Web server functions** call `kemxtri-server`. A signed-in organizer's calls forward that user's bearer session token. Public reads use public `GET` routes.
- **The server's `portal` module** (stage 2 Task 6) gains profiles.
- **Better Auth** stays in `web`, on PostgreSQL since stage 1.
- **Removed:** the web's `node:sqlite` database, `routes/api/console/*`, device tokens, `server/archives.ts` and the backup job. Backups move to the server in stage 6.

**Tech Stack:** as hub stages 1–4.

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 5 of 6). **Builds on:** hub stages 1–4 (merged into `feat/hub`) and portal stage 1.

## Global Constraints

- **Inherited:** everything in hub stages 1–4's Global Constraints applies.
- **Branch:** `feat/hub-5-portal` from `feat/hub`. Merge into `feat/hub`.
- **Portal behaviour is unchanged:**
  - pages, copy, validation messages and redirects stay as in portal stage 1;
  - prices still come from the latest published table;
  - quotes are still computed by `kemxtri-portal-core` (now inside the server).
- **Web → server calls:**
  - signed-in calls send `Authorization: Bearer <the user's session token>`;
  - the web server reads the token from Better Auth's session (`auth.api.getSession` with headers) and never stores it;
  - internal calls the user doesn't make (none in this stage) would use `INTERNAL_TOKEN`.
- **Access:** profile commands use a new `Access::Organizer`, which accepts kind organizer only.
- **Price versions:** the server assigns price table versions itself, so Console no longer numbers versions or keeps an outbox. This replaces portal stage 1's 409/renumber logic.
- **Web data:** the web keeps no SQLite file. `PORTAL_DATA_DIR` is removed from env and compose.

## Review Focus

- **The server is down while an organizer browses.** Public pages render with "Prices are unavailable. Try again later." (existing copy). Account pages show the existing error page, never a crash. Signing in still works, because Better Auth doesn't need the Rust server. → Task 2 check.
- **An organizer's session token is forwarded with another organizer's profile id.** The server takes the profile from the token's user only. Profile commands take no user id. → Task 1 check.
- **Two Console users publish prices at the same moment.** Versions are consecutive and the newer one wins. The portal shows the higher version. → Task 3 check.
- **A sign-up while the server is down.** The account is created by Better Auth. The profile row is created lazily on the first profile read or save, so the organizer is never stuck without a profile. → Task 1 check.
- **Old Console builds that still have the device token sync.** `/api/console/*` returns 410 with `error.portal.updateConsole`, never 500. → Task 2 check.

---

### Task 1: Profiles on the server

**Files:**

- `crates/modules/portal`:
  - step 2: `portal.profiles(user_id TEXT PRIMARY KEY, <the columns of today's web profiles table>, version, changed_by, changed_at_ms)`;
  - `Portal::profile(user_id)`, which creates an empty row when it is missing;
  - `Portal::save_profile(user_id, input, expected_version)`, with the same validation as `apps/web/main/src/server/profile.ts` (postal code 5 digits, …). Move each rule into Rust with the same message keys.
- `apps/server/src/rpc/portal.rs`: `portal_profile` and `portal_save_profile` (Access::Organizer, topic `portal`).
- `apps/web/main/src/server/profile.ts`: calls the server through a small `serverCall(command, args, request)` in `apps/web/main/src/server/hub.ts`, which forwards the bearer token. Errors keep their keys, so the forms' messages are unchanged.

- [ ] **Step 1:** Implement, clippy, typecheck, lint, build.
- [ ] **Step 2:** Scratch:
  - sign up → open Account → an empty profile is created; save → reload → saved;
  - a 3-digit postal code → the same message as portal stage 1;
  - a scratch call with organizer A's token cannot read or write B's profile (there's no parameter for it).
- [ ] **Step 3:** Commit `feat(portal): profiles on the hub`.

### Task 2: Prices and quotes from the server; remove the web database

**Files:**

- Server public routes:
  - `GET /api/v1/public/prices` (latest table, or 404 `error.portal.noPrices`);
  - `POST /api/v1/public/quote` (the existing quote body). Rate-limited to 30/min per IP.
- Web:
  - `server/prices.ts` and `server/quotes.ts` call them;
  - delete `server/db/`, `server/archives.ts`, `server/console/`, the backup job in `server/jobs.ts`, `routes/api/console/*` (replace with one catch-all `routes/api/console/$.ts` → 410 `{ key: "error.portal.updateConsole" }`), and the device-token CLI command;
  - `server.ts` initialize runs only Better Auth migrations;
  - remove `PORTAL_DATA_DIR` from env, compose and docs.

- [ ] **Step 1:** Implement, typecheck, lint, build.
- [ ] **Step 2:** Scratch:
  - the products page and calculator show the same prices and totals as portal stage 1 for the same table (Rp3.300.000 before PPN, Rp3.663.000 total case);
  - stop the server → "Prices are unavailable", sign-in still works, and Account shows the error page;
  - `GET /api/console/ping` → 410.
- [ ] **Step 3:** Commit `feat(portal): web reads prices from the hub`.

### Task 3: Console publishes prices directly

**Files:**

- Server portal module:
  - `publish_price_table { table }` (Access::Owner) assigns `version = max + 1` inside the transaction (`FOR UPDATE` on the latest row), stamps `published_at_ms` and stores it;
  - `price_draft`, `save_price_draft` and `published_version` replace Console's local ones.
- Console:
  - `features/portal/prices-page.tsx` uses `api`;
  - remove Settings → Portal (server URL + device token), the portal sync loop (`workflows/portal/*` remnants), the backup pull of portal archives, and the `portal_*` local tables;
  - the "Published v<n>" badge reads the server.
- Remove the `devices` concept everywhere (grep `device token`, `deviceToken`, `portal_settings`).

- [ ] **Step 1:** Implement, `pnpm api:client`, `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** CDP + scratch:
  - publish from Console → the portal shows the new prices within one page load;
  - two Console users publish at the same time → versions n+1 and n+2, and the portal shows n+2;
  - Staff can't publish (button hidden; RPC 403).
- [ ] **Step 3:** Commit `feat(console): publish portal prices to the hub`.

### Task 4: Docs, gate, merge

- [ ] **Step 1:** Update the portal spec's Status line (sync replaced by the hub), the earlier portal plans 2–5 header note ("superseded — to be rewritten as hub project 2"), `deploy/portal/README.md` (no device token, `INTERNAL_TOKEN`) and the README.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Whole-branch review + fix pass, then merge into `feat/hub`.
