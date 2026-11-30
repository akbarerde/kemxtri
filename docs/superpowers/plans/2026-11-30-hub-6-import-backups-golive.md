# Hub Stage 6 — Import, Backups and Go-live Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Revised 2026-11-30 after hub stage 1** (see the spec's Part B "Revision after stage 1"): `kemxtri-server` lives in `apps/web/main/services`, accounts are in Rust (schema `accounts`, no Better Auth), "portal" is now "organizer", the shared crate is `kemxtri-postgres`, and deploy files are in `deploy/dev` and `deploy/prod`.

**Goal:** Today's real data moves onto the hub with a verification report proving every figure matches. The server is backed up nightly and the backups reach an Owner's PC. Console and Studio ship as Windows installers. `feat/hub` merges into `master` and goes live on the VPS.

**Architecture:**

- **Import:** `kemxtri-server import` (stage 2) gains these:
  - the Studio import: projects → bundles + directory, and codes → registry;
  - the first Owner;
  - seeding of the importing PC's Studio store;
  - a verification report comparing old and new.
- **Backups:** a server job writes a `pg_dump` and a file-store manifest. Console pulls them, like the organizer backup pull of portal stage 1, now through authenticated RPC and file routes.
- **Installers:** Tauri NSIS for both apps.

**Tech Stack:** as hub stages 1–5; `pg_dump` 17 (in the server image).

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 6 of 6; "Migration of today's data", "Backups", "Deploy"). **Builds on:** hub stages 1–5 (merged into `feat/hub`).

## Global Constraints

- **Inherited:** everything in hub stages 1–5's Global Constraints applies.
- **Branch:** `feat/hub-6-golive` from `feat/hub`. This is the stage that merges `feat/hub` into `master`, fast-forward or merge commit.
- **Real data:**
  - the real DB is read only through a backup copy made with SQLite's backup API, to `%APPDATA%\KEMXTRI-hub-backup\kemxtri-before-hub-<date>.db`;
  - the import never opens `%APPDATA%\KEMXTRI\kemxtri.db` itself;
  - after go-live the old Console is not used for writing again. The user is told this in Indonesian before the real run.
- **Any difference stops the import.** The verification report is written to `import-report-<date>.json` and `.txt` next to the copy. It must show 0 differences before go-live.
- **Backups:**
  - at 02:00 Asia/Jakarta: `pg_dump -Fc` to `DATA_DIR/backups/kemxtri-<date>.dump` (`DATA_DIR` from stage 5), plus `files-<date>.json` (the list of file-store SHA-256s);
  - 14 of each are kept;
  - the first tick from 02:00 on makes the day's backup, as fixed in portal stage 1.
- **The user provides:** the VPS (≥ 4 GB RAM recommended), the domain and its DNS, the SMTP/Resend key, and the moment of go-live (a time when nobody uses the old app).
- **Before the real run:** ask the user to pick the go-live time, and confirm before touching the VPS.

## Review Focus

- **A real database with leftovers from older versions:** orphan export runs, retired codes, wristbands without data, voided documents, draft documents. Each is imported or explicitly reported as skipped with its count. Nothing disappears silently. → Task 1 check.
- **The import fails halfway** (network, a bad row). The target database is left empty or untouched (one transaction per run, or an explicit wipe of `kemxtri_*` schemas before retrying), never half-imported. → Task 1 check.
- **A backup taken while users are writing.** `pg_dump` gives a consistent snapshot. The file list is taken after the dump, so every file the dump references exists. A restore of that pair opens with all figures matching the moment of the dump. → Task 2 check.
- **The Owner PC is offline for a week.** On return, Console pulls only the newest backup and the missing files, not seven dumps. It keeps 14 local backups. → Task 2 check.
- **An old Console or Studio build against the new server**, or a new build against an old server. The apps show "Update KEMXTRI …" from the `apiVersion` check and never write. → Task 3 check.

---

### Task 1: Complete import with verification

**Files:**

- `kemxtri-server import` (`apps/web/main/services/src/import/`):
  - `--modules all` (in order: partners, inventory, sales, purchasing, finance, organizer, studio, codes);
  - `--owner-email <e> --owner-name <n>` creates the first Owner (the same logic as `create-owner`);
  - `--seed-studio <dir>` writes the importing PC's Studio store: it runs the same Studio migrations and copies the Studio tables, then marks every project `held = false` at the imported bundle version.
- Studio import:
  - for each project, build a bundle with `project_file::export` logic from the copy (reuse the code; don't fork it);
  - upload it into the file store and `studio.bundles` v1;
  - write the directory rows;
  - copy `dataset_issued_codes` into `studio.issued_codes`.
- `apps/web/main/services/src/import/verify.rs`: `verify(src: &rusqlite::Connection, pool: &Pool) -> Report`. Each line is `{ check, old, new, equal }`:
  - row counts per table;
  - stock on hand per material;
  - open reservations per wristband;
  - totals per document series and status;
  - the trial balance per account;
  - every report from the Reports page for each of the last 12 months;
  - the code registry counts (active/retired);
  - project and wristband counts with their statuses.

  Exit code 0 only with all lines equal.

- Wipe: `--wipe` drops and recreates the module schemas on the target (refused when `DATABASE_URL`'s host isn't `localhost` unless `--i-understand-this-is-the-live-server` is also given).

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch, on a backup copy of the real DB and `kemxtri_scratch_import`:
  - full import → report 0 differences;
  - open Studio seeded from it and Console on the server → spot-check 3 projects, 3 invoices and the balance sheet against `master`'s app on the same copy;
  - kill the import halfway → the target is empty after the error, and the retry succeeds.
- [ ] **Step 3:** Commit `feat(import): complete import with verification report`.

### Task 2: Server backups and the Owner's copy

**Files:**

- `apps/web/main/services/src/backups.rs`:
  - the nightly job (Global Constraints);
  - commands `backups_list` (Owner) and `files_since { after }` (Owner, pages of 500, as portal stage 1);
  - routes `GET /api/v1/backups/:name` and `GET /api/v1/files/:sha`, which stream, require an Owner session, and answer 404 on traversal attempts.
- Console:
  - `src-tauri/src/backups.rs`, a pull loop for an Owner session only, every 6 h and on Settings → Backups → **Pull now**;
  - writes to `%APPDATA%\KEMXTRI Console\server-backups\` (newest dump only, 14 kept, files mirrored by SHA);
  - downloads use the stall timeout (portal stage 1 review fix), not a total timeout;
  - Settings → Backups shows the last pull and the newest backup date.
- `deploy/prod/README.md`: restore procedure:
  1. stop `web`;
  2. `pg_restore --clean` the dump into the `postgres` container;
  3. copy the files back by SHA;
  4. start.

- [ ] **Step 1:** Implement, `pnpm api:client`, `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** Scratch:
  - run the backup now with a new `HUB_JOBS_NOW` override (honored only on local origins) while a script writes invoices → restore into a fresh container → the verification report against the moment of the dump shows 0 differences;
  - leave Console offline across 7 fake days of backups → one pull fetches only the newest dump;
  - Staff session → backups are 403.
- [ ] **Step 3:** Commit `feat(server): nightly backups pulled by the Owner`.

### Task 3: Installers, version check and deploy

**Files:**

- Both apps:
  - `tauri.conf.json` bundles NSIS (per-user install), product names "KEMXTRI Console" and "KEMXTRI Studio", version from the root `package.json`;
  - root scripts `console:build` and `studio:build`.
- `apiVersion` handling (stage 3 Task 1) is checked on every start, not only on sign-in.
- `deploy/prod/compose.yaml`: `caddy`, `web` (the `kemxtri-server` image with both frontends), `postgres`, with only Caddy public. `deploy.mjs` (`pnpm prod:deploy`) keeps building that image; migrations run on start, as they do already.
- `deploy/prod/setup-vps.sh`: Postgres volume, swap 2 GB when RAM < 4 GB.

- [ ] **Step 1:** Implement, build both installers, `pnpm check`.
- [ ] **Step 2:** Scratch:
  - install both on this PC under a scratch Windows user profile (or in a fresh `KEMXTRI_DATA_DIR`), sign in against the local server, open Console and Studio;
  - build a server with `apiVersion: 2` → both apps show the update notice and write nothing.
- [ ] **Step 3:** Commit `feat: installers and hub deploy`.

### Task 4: Go-live

- [ ] **Step 1:** Write the docs:
  - README "Platform" section;
  - spec Status line ("Hub built");
  - check that the portal plans 2–5 carry the "superseded by hub project 2" note (stage 5);
  - Help pages in both apps about sign-in and offline.
- [ ] **Step 2:** `pnpm check`, then a whole-branch review of `feat/hub` against `master` + fix pass.
- [ ] **Step 3:** With the user's chosen time and confirmation:
  1. back up the real DB (Global Constraints);
  2. deploy to the VPS;
  3. `create-owner` for the user;
  4. run the import against the VPS (through an SSH tunnel to Postgres) with `--seed-studio` for this PC → report 0 differences;
  5. merge `feat/hub` into `master`;
  6. install both apps on this PC, pointed at the VPS;
  7. restart the dev app setup on a local scratch server, not the real data.

  Report the verification summary to the user in Indonesian.
