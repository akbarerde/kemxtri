# Hub Stage 4 — Studio Offline and Shared Projects Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Revised 2026-11-30 after hub stage 1** (see the spec's Part B "Revision after stage 1"): `kemxtri-server` lives in `apps/web/main/services`, accounts are in Rust (schema `accounts`, no Better Auth), "portal" is now "organizer", the shared crate is `kemxtri-postgres`, and deploy files are in `deploy/dev` and `deploy/prod`.

**Goal:**

- **Shared projects:** any Studio PC can open any project. One PC at a time edits it after checking it out.
- **Offline work:** Studio keeps designing and printing while offline, within the sheets already reserved for each wristband. The production done offline reaches stock and journals exactly once.
- **Unique codes:** QR and number codes stay unique across all PCs.

**Architecture:**

- **Projects on the server:** each project is a directory row plus a versioned **bundle** in the server's file store. The bundle is today's `.kemxtri` project file from `workflows/project_file.rs`.
- **Studio's local store:** it records which projects it holds, at which base version, and whether they are dirty.
- **Outbox:** facts and production events go into a Studio outbox, reusing the organizer sync's outbox + backoff pattern, and are sent in order with idempotency keys.
- **Codes:** the code registry moves to the server. Studio registers the codes it draws before using them.

**Tech Stack:** as hub stages 1–3.

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 4 of 6; "Studio as its own app"). **Builds on:** hub stages 1–3 (merged into `feat/hub`).

## Global Constraints

- **Inherited:** everything in hub stages 1–3's Global Constraints applies.
- **Branch:** `feat/hub-4-studio` from `feat/hub`, merged back into `feat/hub`.
- **Bundles:**
  - stored content-addressed (SHA-256) under `FILES_DIR/bundles/`;
  - `studio.bundles(project_id, version BIGINT, sha256, size, created_by, created_at_ms, PRIMARY KEY(project_id, version))`;
  - the 10 newest versions per project are kept.
- **Locks:**
  - `studio.locks(project_id PRIMARY KEY, user_id, device_id, since_ms, base_version)`;
  - only the holder may check in;
  - the server refuses a check-in whose `base_version` isn't the latest with Conflict `error.studio.staleBundle`.
- **Automatic check-in:** every 5 minutes while online and dirty, when the user presses **Done editing** (check-in + release), and when Studio closes cleanly.
- **Offline Generate:** allowed while `sheets_needed ≤ reserved_sheets_cached` for that wristband. `reserved_sheets_cached` is the server's reservation at the last sync minus the sheets of offline runs not yet sent. Otherwise it refuses with "Connect to the server to take more stock".
- **Production events:** `runKey = UUID v7`, made before the files are written. A run whose files failed is never sent.
- **Codes:**
  - `studio.issued_codes(code TEXT PRIMARY KEY, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms)`, global;
  - drawing generated codes needs the server;
  - imported or manual codes may be added offline. They are checked at check-in, and a clash marks the wristband `codeClash`, which blocks its Generate until the codes change.
- **Copy (Indonesian copy in Studio's i18n):**
  - lock badge: "Being edited by {name} on {device}";
  - read-only notice: "Read-only — check out this project to edit";
  - stale-lock action (Owner, Console): "Break lock";
  - conflict copy: "{project} (conflict copy {date})".

## Review Focus

- **A PC goes offline after checking out, prints three runs, and comes back two days later.** The three runs reach stock and journals once each, in order. The bundle checks in, and nobody else could edit meanwhile. → Task 3 check.
- **An Owner breaks the lock of an offline PC, which keeps working and comes back.** Its production events still count. Its edits become a conflict copy instead of overwriting the newer bundle, and the PC releases the project. → Task 2 check.
- **Studio crashes between taking sheets and writing the PDF, online or offline.** Online, the take is returned on the next start (the run was never committed locally). Offline, the event is never sent. Stock ends as if the run never happened. → Task 3 check.
- **Two PCs draw codes for different wristbands at the same moment.** The server registers each code once. The PC that loses a code draws a replacement, and the final data of both wristbands holds no shared code. → Task 4 check.
- **A bundle upload interrupted halfway** (Wi-Fi drop). The server keeps the previous version. Studio retries the whole check-in, and the project is never left without a readable latest bundle. → Task 2 check.

---

### Task 1: Studio's sync foundation

**Files:**

- Studio `db.rs`: system migration step for:
  - `sync_projects(project_id PRIMARY KEY, held BOOLEAN, base_version INTEGER, dirty BOOLEAN, read_only_version INTEGER, conflict_of TEXT)`;
  - `sync_outbox(id INTEGER PRIMARY KEY AUTOINCREMENT, key TEXT UNIQUE, kind TEXT, body TEXT, created_at_ms, attempts, last_error)`;
  - `sync_reserved(wristband_id PRIMARY KEY, material, sheets INTEGER, synced_at_ms)`.
- `src-tauri/src/sync/`, with the loop copied from the organizer sync's `workflows/organizer/sync.rs` design: worker mutex, wake, a 30 s interval, backoff up to 10 min, and outbox draining in id order.
  - A permanent error (422, or 409 other than a lock conflict) marks the item failed, and the item is shown in Studio's status popover with Retry/Discard.
  - Later items of **other wristbands** keep sending. Items of the same wristband wait.
- `server_link.rs` from stage 3: when offline, enqueue the facts instead of failing.
- Status popover in the Studio footer: online/offline, pending items, failed items.

- [ ] **Step 1:** Implement, `pnpm bindings`, clippy, typecheck.
- [ ] **Step 2:** Scratch:
  - offline, change a quantity three times → one fact per change queued; online → sent in order, and the server reservation matches the last one;
  - force a 422 on one item → it is marked failed and other wristbands' items still send.
- [ ] **Step 3:** Commit `feat(studio): sync loop and outbox`.

### Task 2: Shared projects, check-out and check-in

**Files:**

- Server `services/studio_projects.rs` (Access::Internal, topic `studio`):
  - `studio_list_projects` (directory + lock + latest version);
  - `studio_checkout { projectId }` → `{ version }`, or Conflict `error.studio.locked { name, device }`;
  - `studio_checkin { projectId, baseVersion, release: bool }`, with the bundle as a multipart upload at `POST /api/v1/studio/bundles/:projectId`: the bytes are stored first, then one transaction checks the lock and the base, inserts the version, updates the directory rows from the bundle's facts, and optionally releases;
  - `studio_release`;
  - `studio_break_lock` (Access::Owner);
  - `GET /api/v1/studio/bundles/:projectId/:version` (auth) streams the bundle.
- Studio:
  - the project list shows every server project with its lock badge;
  - open = download the latest bundle into a read-only cache (imported with `project_file` into a separate read-only SQLite under `cache/<projectId>.db`, opened read-only);
  - **Edit** = check out → import into the main store → `held = true`;
  - auto check-in by the rules in Global Constraints, with the bundle written by `project_file::export`;
  - **broken lock** detected at check-in (`error.studio.notHolder`): keep the local project as a conflict copy (new project id, name "{project} (conflict copy {date})", not linked to any Sales Order) and release.
- Console: Settings → Studio locks (Owner), with **Break lock** per row.

- [ ] **Step 1:** Implement, `pnpm api:client`, `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** CDP with two Studio instances (two `KEMXTRI_DATA_DIR`s, two users):
  - A checks out → B sees the badge and a read-only view;
  - A edits and presses Done → B opens and sees A's edit;
  - B tries to check in without the lock (scratch RPC) → refused;
  - break A's lock while A is offline; A edits; A comes online → a conflict copy is created, A's project is released, and B can check out;
  - kill the network halfway through an upload → the server's latest version is unchanged, and the retry succeeds.
- [ ] **Step 3:** Commit `feat(studio): shared projects with check-out`.

### Task 3: Offline Generate and production events

**Files:**

- Studio `workflows/generate.rs`:
  - **Online:** `production_take` before writing files and `production_return` on file failure (as stage 3). Also store `pending_take(runKey)` locally before the call. At start, any `pending_take` without a committed local run calls `production_return`.
  - **Offline:** check `sync_reserved` minus unsent runs; refuse beyond that; write files; then, in one local transaction, record the run and enqueue `production_event { runKey, wristbandId, material, sheets, reference, printedAtMs }`.
- Server `production_event` (idempotent on `runKey`):
  - consumes from the wristband's reservation and books `ledger::production`;
  - when stock is short (possible only if Console moved stock meanwhile), it still records the event but marks it `held` with `error.inventory.insufficientStock`;
  - Console lists held events under Inventory → "Held production" (Owner resolves: receive stock, then **Book**).
- `sync_reserved` is refreshed from `studio_reservations { wristbandIds }` on each sync.

- [ ] **Step 1:** Implement, clippy, typecheck, lint.
- [ ] **Step 2:** Scratch + CDP:
  - offline, 3 runs within the reservation → files written, 3 events queued; online → stock −sheets ×3 and 3 production journals, each once (send the queue twice → no doubles);
  - offline, a run beyond the reservation → refused with the copy;
  - online, kill Studio after `production_take`, before the files → on restart the take is returned and stock is back;
  - Console moves the material to 0 while Studio is offline with a reservation → the event arrives held, and Console shows it under Held production.
- [ ] **Step 3:** Commit `feat(studio): offline printing within reserved stock`.

### Task 4: One code registry

**Files:**

- Server:
  - `studio.issued_codes` (Global Constraints);
  - `codes_register { wristbandId, projectId, source, codes: string[] } → { taken: string[] }` (registers the free ones in one transaction, `ON CONFLICT DO NOTHING`);
  - `codes_retire { wristbandId, codes }`;
  - `codes_search { needle, limit }`;
  - `codes_counts`.
- Studio dataset store:
  - `ever_issued` and `issue()` for **generated** codes go through `codes_register`, and taken codes are redrawn (loop until none are taken, at most 10 rounds, then `error.dataset.codesExhausted`);
  - generated-code creation needs the server ("Connect to the server to make new codes");
  - imported and manual codes are registered locally as pending and sent at check-in; any `taken` marks the wristband `codeClash` with the clashing codes listed on the Data page;
  - Codes page search reads the server while online and the local registry while offline.
- Import support for stage 6: `kemxtri-server import --modules codes` copies `dataset_issued_codes`.

- [ ] **Step 1:** Implement, clippy, typecheck, lint.
- [ ] **Step 2:** Scratch:
  - two parallel `codes_register` calls with 500 overlapping codes → each code is registered once and the two `taken` lists are disjoint and complete;
  - Studio draws 10,000 random codes with the server pre-seeded with 3 of the candidates → the final data has none of the 3;
  - an offline import of a code already issued elsewhere → at check-in the wristband shows the clash and Generate is refused.
- [ ] **Step 3:** Commit `feat(studio): one code registry on the server`.

### Task 5: Docs, gate, merge

- [ ] **Step 1:** Studio Help: sharing projects, offline, locks and codes. Add a README note and the spec Status line.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Whole-branch review + fix pass, then merge into `feat/hub`.
