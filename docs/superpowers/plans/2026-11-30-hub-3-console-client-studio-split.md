# Hub Stage 3 — Console as Client, Studio Moved Out Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Revised 2026-11-30 after hub stage 1** (see the spec's Part B "Revision after stage 1"): `kemxtri-server` lives in `apps/web/main/services`, accounts are in Rust (schema `accounts`, no Better Auth), "portal" is now "organizer", the shared crate is `kemxtri-postgres`, and deploy files are in `deploy/dev` and `deploy/prod`.

**Goal:**

- **Console:** becomes the ERP app on `kemxtri-server`. Team members sign in, see each other's changes live, and keep a read-only view when offline. An Owner manages users.
- **Studio:** the Studio screens and modules move into a new `apps/native/studio`. It keeps its local SQLite store and calls the server for stock while online.

**Architecture:**

- **Console's ERP screens** swap `commands.*` (Tauri) for `api.*` (`@workspace/api-client`), and its Rust side shrinks to session, keychain and window helpers.
- **Studio** gets the Studio routes, features, commands, workflows and module crates by `git mv`. Its few stock touchpoints go through a `ServerLink` that calls the server's RPC commands.
- **Shared sign-in pieces:** `packages/session` holds the TypeScript side, and `crates/desktop-session` holds the keychain side.

**Tech Stack:**

- As hub stages 1–2.
- `keyring` 3 (Windows Credential Manager).
- `@tanstack/query-persist-client-core` + `@tanstack/query-async-storage-persister` with `idb-keyval`.

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 3 of 6). **Builds on:** hub stages 1–2 (merged into `feat/hub`).

## Global Constraints

- **Inherited:** everything in hub stages 1–2's Global Constraints applies.
- **Branch:** `feat/hub-3-console` from `feat/hub`, merged back into `feat/hub`.
- **Workspace:** Console must be back in the workspace and in `pnpm check` by the end of this stage.
- **Screens don't change:**
  - Console screens keep their routes, layout and copy.
  - Only their data calls change, plus three new UI pieces: the conflict message, the offline banner and sign-in.
  - Feature files import `api` from `@workspace/api-client` in place of `commands` from `@/lib/ipc/bindings` for server commands.
- **Data locations:**
  - Console keeps no business data locally, only its query cache and settings in `%APPDATA%\KEMXTRI Console`.
  - Studio's data folder is `%APPDATA%\KEMXTRI Studio`, overridable with `KEMXTRI_DATA_DIR` as today.
  - Neither app ever opens `%APPDATA%\KEMXTRI`.
- **Server settings:**
  - The server URL is a setting in both apps: default `https://<ORGANIZER_DOMAIN>` (the server answers the API on either site), `http://localhost:8080` in dev.
  - Each app makes a device id (UUID v7) on first start, stored in its settings file and sent as `X-Device-Id`.
- **Copy:**
  - Sign-in screen title: "Sign in to KEMXTRI Console" / "Sign in to KEMXTRI Studio".
  - Conflict: "Someone else changed this. Reload to see their changes." with a "Reload" button.
  - Offline banner: "Offline — changes are paused. You're seeing the last data loaded."

  Indonesian copy goes in each app's i18n.

- **Roles:**
  - Studio users may be Owner or Staff.
  - Organizer, organizer staff and attendee accounts are refused by both apps with `error.auth.internalOnly`: "This account can't sign in here."

## Review Focus

- **The network drops while a save is in flight.** The form keeps its input and shows "Couldn't reach the server — try again". A retry with the same `Idempotency-Key` never creates a second document. → Task 2 check.
- **The session expires or the Owner disables the user while Console is open.** The next call returns 401. The app goes to sign-in, keeps the current route and opens it again after sign-in, and leaves no stale data on screen for another user. → Task 1 check.
- **Another user changes a document that is open in a form.** The list updates live. The open form keeps its edits until save, and the save then shows the conflict message instead of overwriting. → Task 3 check.
- **Console starts offline with an empty cache** (a new PC). It shows sign-in with "Can't reach the server" and a retry, and it never shows a crashed screen. → Task 3 check.
- **Studio prints online while another Console user moves the same material's stock.** Generate takes sheets through the server in one transaction. A short stock refuses with today's `error.inventory.insufficientStock` message. → Task 5 check.

---

### Task 1: Sign-in for desktop apps

**Files:**

- New crate `crates/desktop-session` (`kemxtri-desktop-session`):
  - `get_session(app_id: &str) -> Result<Option<String>, String>`, `set_session(app_id, token)`, `clear_session(app_id)`, using `keyring` with service `KEMXTRI <app_id>`;
  - `device_id(data_dir: &Path) -> String`.
- `packages/session` (`@workspace/session`):
  - `<SessionProvider app="console" | "studio">` with `useSession() → { user, signIn(email, password), signOut() }`;
  - signs in through `POST <server>/api/auth/sign-in/email` without an `Origin` header and reads `{ token }` from the JSON body (stage 1's Rust accounts);
  - then `api.whoami()` refuses non-internal users;
  - configures `@workspace/api-client` (`getToken`, `deviceId`, `onSignedOut` → clears the session and goes to `/sign-in?next=<route>`);
  - `<SignInPage />` with email, password, and a server URL field under "Server settings";
  - checks `api.appInfo().apiVersion === 1`, otherwise shows "Update KEMXTRI Console to keep working".
- Console:
  - `src/routes/sign-in.tsx`;
  - `__root.tsx` wraps the app in `SessionProvider` and redirects signed-out users;
  - Tauri commands `session_get`, `session_set`, `session_clear` and `device_id` via `desktop-session`;
  - the user menu in the sidebar footer (name, role, Sign out).

- [ ] **Step 1:** Implement, then run `pnpm bindings`, clippy, typecheck and lint.
- [ ] **Step 2:** CDP + scratch with a local server (`pnpm dev:db` and `kemxtri-server` from stage 1):
  - an owner signs in, restarts the app, and is still signed in (token in Credential Manager);
  - an organizer account → "This account can't sign in here.";
  - with `disabled = true` set while open → the next action goes to sign-in, and after signing in again it returns to the same route;
  - sign out → the token is removed from Credential Manager.
- [ ] **Step 3:** Commit `feat(console): sign in to the server`.

### Task 2: ERP screens on the API

**Files:**

- Every file under `apps/native/console/src/features/{partners,inventory,sales,purchasing,finance,reports,erp-dashboard,organizer}`, plus the ERP routes. Their `queries.ts` call `api.<command>` with the same arguments.
- **Mutations:** each mutation makes one `crypto.randomUUID()` idempotency key per user action and reuses it on retry. Add `packages/api-client/src/query.ts` with `useServerMutation(fn, { topics })`, which keeps the key for the life of the mutation attempt.
- **Forms:** forms that edit versioned records send `expectedVersion` (the loaded `version`).
- **Errors:** `src/lib/ipc/errors.ts` handles server `CommandError`s the same way. Network failure shows "Couldn't reach the server — try again".
- **Cleanup:** remove the ERP Tauri commands from `src-tauri/src/commands`, the ERP and organizer workflows, and the ERP module crates and `kemxtri-organizer` from Console's `Cargo.toml`. Settings → Organizer (device token sync) stays until stage 5. Run `pnpm bindings`.

- [ ] **Step 1:** Implement, `pnpm bindings`, clippy, typecheck, lint, build.
- [ ] **Step 2:** CDP on a scratch import (stage 2's tool):
  - every ERP page opens and shows the same figures as `master`'s Console on the same copy (customers, items, a Sales Order, an Invoice, Journal, each report);
  - create → finalize → pay an Invoice;
  - kill the server mid-save → the error copy appears and the form is kept; restart and retry → exactly one document.
- [ ] **Step 3:** Commit `feat(console): ERP screens on the server`.

### Task 3: Live updates, conflicts and offline

**Files:**

- `src/lib/server-events.ts`: subscribes after sign-in. A topic maps to query-key prefixes, kept in one table, `topicKeys: Record<Topic, QueryKey[]>`. For example, `sales` → `[["sales"], ["erp-dashboard"], ["reports"]]`; take the actual prefixes from each feature's `queries.ts`. `onReconnect` invalidates all.
- `src/lib/offline.ts`: `useOnline()`, based on the events connection plus `navigator.onLine`.
- **Query cache:** `QueryClient` gets `persistQueryClient` with an IndexedDB persister (`idb-keyval`), `maxAge` 7 days and buster = the API version. The cache is cleared on sign-out and when a different user signs in.
- **Offline:**
  - `<OfflineBanner />` in the app shell;
  - every mutation button uses `useCanWrite()` (false when offline), and the mutation cache rejects when offline as a second guard.
- **Conflicts:** Conflict `error.conflict` shows the conflict copy with "Reload", which refetches the record and resets the form.

- [ ] **Step 1:** Implement, typecheck, lint.
- [ ] **Step 2:** CDP with two Console instances as two users:
  - A edits a customer and B's list updates within 2 s;
  - both open the same draft, A saves, then B saves → B sees the conflict copy, and "Reload" shows A's change;
  - disconnect (stop the server) → banner, buttons disabled, cached pages still open;
  - new Windows profile + server stopped → sign-in with "Can't reach the server" and retry.
- [ ] **Step 3:** Commit `feat(console): live updates and offline view`.

### Task 4: Users (Owner)

**Files:**

- Server `services/users.rs` (Access::Owner), on `accounts.users` (same process, no extra grant). Commands:
  - `list_users` (internal accounts);
  - `invite_user { email, name, role }`: creates the internal user without a password and sends the existing reset link (`accounts.links`, purpose `reset`) as the invitation, on the organizer origin's `/reset-password` page;
  - `set_user_role`;
  - `set_user_disabled`, which also deletes that user's sessions.

  The last Owner can't be demoted or disabled (`error.users.lastOwner`).

- Console: `src/features/settings/users.tsx` under Settings → Users, visible to Owners.
- Role checks per command: Owner-only commands (Global Constraints of stage 2) answer 403 for Staff, and Console hides their buttons for Staff.

- [ ] **Step 1:** Implement, `pnpm api:client`, clippy, typecheck, lint.
- [ ] **Step 2:** Scratch + CDP:
  - invite → the email (logged in dev) sets the password → sign in as Staff;
  - Staff doesn't see Settings → Users or the account editing, and calling one by RPC → 403;
  - disable a signed-in user → they're signed out within one call;
  - demoting the only Owner → refused.
- [ ] **Step 3:** Commit `feat(console): users and roles`.

### Task 5: Studio moves out

**Files:**

- New `apps/native/studio` (package `studio`, Tauri identifier `id.kemxtri.studio`, product name "KEMXTRI Studio", same window and theme setup as Console, icons from `KemxtriMark`). Move with `git mv`, so history follows:
  - routes `index` (Studio home), `projects/*`, `exports`, `codes`;
  - features `projects`, `artwork`, `canvas`, `dataset`, `codes`, `generate`, `history`, `dashboard`;
  - commands `projects`, `artwork`, `canvas`, `dataset`, `generate`, `history`, `preview`, `project_file`, `backup`;
  - workflows `canvas`, `cascade`, `dataset`, `generate`, `history`, `preview`, `project_file`, `status`, `wristband`, `backup`;
  - `db.rs`, with only the Studio module migrations plus `system`. The ERP modules (inventory, partners, sales, purchasing, finance, and the organizer module, whose recorded name is still `portal`) are **retired** in Studio's runner: their recorded versions are ignored, not `NewerData`, and their tables are left untouched. A scratch copy of today's full database therefore opens in Studio.
- **Sidebar tabs:**
  - Console keeps `erp` and `chat`, and its home becomes `/erp`.
  - Studio has `studio` only.
  - Settings and Help exist in both, with only their own sections.
- **Studio ↔ ERP:** `apps/native/studio/src-tauri/src/server_link.rs` replaces every direct use of the ERP crates:
  - `sync_reservation(wristband_id)` sends the wristband's facts (`studio_wristband_facts { id, projectId, name, material, quantity, printedLastRow, exportLocked, status, issuedCodes }`). The server upserts the directory row and recomputes the reservation in one transaction.
  - Generate calls `production_take { wristbandId, material, sheets, reference, runKey }` before writing files, and `production_return { runKey }` when the files fail. Both are idempotent on `runKey`, and the server runs `consume_sheets` + `ledger::production` and their reverses.
  - The material and customer pickers read `list_items` and `list_partners` via the API.
  - While offline, these calls fail with "Connect to the server to print". Stage 4 adds offline.
- Server: the commands `studio_wristband_facts`, `studio_project_facts`, `studio_delete_facts`, `production_take` and `production_return` (Access::Internal, topics `studio` + `inventory` + `finance`).
- Studio sign-in uses `@workspace/session` with `app="studio"`.

- [ ] **Step 1:** Implement, `pnpm bindings` (both apps), clippy, typecheck, lint, build.
- [ ] **Step 2:** CDP + scratch, on Studio with `KEMXTRI_DATA_DIR` = a scratch copy of the real DB and the server on the matching import:
  - open a project, change a wristband quantity → the server reservation changes (Console Inventory shows it live);
  - Generate → stock and the production journal on the server equal what `master` books for the same run;
  - with the material short → refused with the insufficient-stock message;
  - make the PDF write fail (read-only output folder) → the sheets are returned;
  - Console no longer shows Studio pages, and Studio no longer shows ERP pages.
- [ ] **Step 3:** Commit `feat(studio): Studio becomes its own app`.

### Task 6: Docs, gate, merge

- [ ] **Step 1:**
  - README: two desktop apps, sign-in and roles.
  - Help pages in each app for its own features (move the existing Help sections).
  - Spec Status line.
- [ ] **Step 2:** `pnpm check`. Expected: green, with Console and Studio both in the workspace.
- [ ] **Step 3:** Whole-branch review + fix pass, then merge into `feat/hub`.
