# M1 Projects & Wristbands Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **No test files.** The user decided (2026-11-23) that the monorepo keeps no
> `*.test.*` files, test crates, `#[cfg(test)]` modules, or test runners. Each
> task is verified with typecheck, lint, build and Clippy, by running the app,
> and with **throwaway check scripts kept in the session scratchpad (outside
> the repo, never committed)**. Those scripts must cover the exact cases listed
> under each task's "Checks". This overrides the TDD steps of the sub-skills.

**Goal:** Operators can create, edit and delete projects and their wristbands
(Name, Category, Quantity, security cut, add-ons). The `dashboard-01` shell in
Kemxtri Console shows live data instead of samples.

**Architecture:**

- **Module crate.** A new `crates/modules/projects` crate (`kemxtri-projects`)
  holds a pure `domain`, an `application` layer (a `Projects` facade, DTOs and a
  repository port) and an `infrastructure` layer (the SQLite repository and
  migrations).
- **Composition root.** `apps/native/console/src-tauri` registers the module's
  migrations and exposes **async** tauri-specta commands. A read-only
  `dashboard_overview` workflow sits here too.
- **Frontend.** Per-module features live under
  `apps/native/console/src/features/`. They use TanStack Query for data and
  mutations and TanStack Form for forms; routing is file-based.

**Tech Stack:**

- Rust: rusqlite 0.43, tauri 2.12, tauri-specta 2.0.0-rc.29,
  tauri-plugin-single-instance 2.5.
- Frontend: React 19, TanStack Router, Query, Form 1.x and Table 9, zod 4.

**Spec:** `docs/superpowers/specs/2026-11-23-wristband-vdp-design.md`. The
relevant sections are "Domain decisions", "Clean-architecture rules", "IPC &
frontend", "App shell: shadcn block `dashboard-01`", "Verification", and
milestone M1. The existing `db`, `ipc`, `commands`, and `state` modules live in
`apps/native/console/src-tauri/src/`.

## Global Constraints

- **Domain limits:**
  - project name: 1–120 characters after trimming, counted as Unicode chars;
  - project description: at most 2,000 characters;
  - wristband name: 1–120 characters, **unique within its project**, compared
    case-insensitively after trimming;
  - category: 1–40 characters, free text;
  - Quantity: an integer from **1 to 100,000**.
- **Defaults for a new wristband:** security cut **Left**, QR code **on**,
  sequential number **on**, status `in_progress`.
- **Status values:** `in_progress`, `ready_to_export`, `exported`. Only
  `in_progress` is produced in M1; later milestones set the others.
- **Clean architecture** (checked in review; there is no test crate):
  - the module's `domain/` must not use `serde`, `specta`, `rusqlite`,
    `tauri`, `std::fs`, `std::net`, `std::process`, or `infrastructure::`;
  - module tables are prefixed `projects_`;
  - the module depends only on `kemxtri-kernel` plus `rusqlite`, `serde`,
    `specta` and `thiserror`.
- **DTOs:**
  - DTOs crossing IPC never contain `i64`/`u64`; specta exports those as
    `bigint`. Timestamps are `f64` milliseconds and counts are `u32`.
  - IDs travel as lowercase hyphenated UUID strings.
- **Commands:** every DB command is `async`, so it runs off the main thread and
  never blocks the window.
- **Frontend rules:**
  - Never import `@tauri-apps/api/core` outside
    `apps/native/console/src/lib/ipc/`. An ESLint rule enforces this.
  - Pure helper modules (`quantity.ts`, `errors.ts`, `status.ts`,
    `suggest-categories.ts`, `crumb.ts`, `series.ts`) use **relative imports
    only**, so the scratch check scripts can load them with
    `node --experimental-strip-types`.
  - UI copy is English. Format quantities with `Intl.NumberFormat("en-US")`,
    for example `10,000`.
- **Versions and commits:**
  - Exact pins stay: `specta =2.0.0-rc.28`, `tauri-specta =2.0.0-rc.29`,
    `specta-typescript =0.0.15`, Tauri 2 only.
  - Conventional Commits, each ending with
    `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Toolchain:** add `rust-version = "1.90"` to `[workspace.package]`.

## Review Focus

1. **Quantity typed with Indonesian thousand separators.** An operator types
   `10.000` meaning ten thousand.
   - Expected: it is read as 10,000, never as 10.
   - `10.5`, `1e5`, `-3` and `0` are rejected with a clear message.
   - _Check:_ Task 4, the `parseQuantity` cases.
2. **Names that are whitespace or non-ASCII.** `"   "` is rejected, while
   `"Festival Musik Ölé 🎉"` is accepted. The 120-character limit counts
   characters, not bytes. _Check:_ Task 1.
3. **The same wristband name with different case or spacing.** `" VIP "` and
   `"vip"` in one project are duplicates; the same name in another project is
   fine. _Check:_ Task 2.
4. **A stale link to a deleted project or wristband,** for example from Recent
   projects or browser history.
   - Expected: a "not found" page with a way back, not a crash or an endless
     skeleton.
   - _Check:_ Task 4 (`isNotFound`) and the manual check in Task 5.
5. **The app launched a second time while it is already open.**
   - Expected: the existing window is focused and no second writer starts.
   - _Check:_ the Task 3 manual check, which launches the exe twice and
     expects one process.

### How scratch checks run

- **Rust:** create a standalone crate in the scratchpad (its `Cargo.toml` has
  an empty `[workspace]` table, so it is not part of the repo workspace) that
  depends on `kemxtri-projects` and `kemxtri-kernel` by absolute path. Its
  `main.rs` opens an in-memory SQLite database, enables
  `PRAGMA foreign_keys=ON`, runs every `kemxtri_projects::migrations()` step,
  uses a local fixed clock (`struct Fixed(i64); impl Clock for Fixed`), runs the
  task's cases with `assert!`/`assert_eq!`, and prints `ALL CHECKS PASSED`.
- **TypeScript:** a `.mjs` script in the scratchpad that imports the helper
  modules by absolute path, run with `node --experimental-strip-types`, using
  `node:assert/strict`.
- **UI:** run `pnpm tauri dev` with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` and
  drive or inspect the page through the Chrome DevTools Protocol (DOM queries,
  screenshots).
- Delete nothing in the repo for these; never commit scratch files.

---

### Task 1: `projects` module — domain

**Files:**

- Create:
  - `crates/modules/projects/Cargo.toml` (package `kemxtri-projects`);
  - `crates/modules/projects/src/lib.rs`;
  - `crates/modules/projects/src/domain/{mod.rs,project.rs,wristband.rs,error.rs}`.
- Modify: `Cargo.toml` (add the member `crates/modules/projects` and
  `rust-version = "1.90"`)

**Interfaces:**

- Consumes: `kemxtri_kernel::define_id!`.
- Produces (crate-private, `pub(crate)`):
  - `ProjectId` and `WristbandId`, built with `define_id!`.
  - `DomainError` (`thiserror`, `PartialEq`):
    `Empty { field: &'static str }`,
    `TooLong { field: &'static str, max: usize }`,
    `OutOfRange { field: &'static str, min: u32, max: u32 }`, and
    `UnknownValue { field: &'static str, value: String }`.
  - `ProjectName::parse(&str)` (`field = "name"`, max 120) and
    `Description::parse(&str)` (`field = "description"`, max 2000; empty is
    allowed).
  - `WristbandName::parse` (`"name"`, max 120), `Category::parse`
    (`"category"`, max 40), and `Quantity::new(u32)` (`"quantity"`,
    1..=100_000).
  - Each has `as_str()` / `get()`. `WristbandName::key(&self) -> String`
    returns the trimmed, lowercased value used for uniqueness.
  - `SecurityCut { Left, Right }` and
    `WristbandStatus { InProgress, ReadyToExport, Exported }`, each with
    `as_str()` (`"left"`/`"right"`; `"in_progress"`/`"ready_to_export"`/`"exported"`)
    and `parse(&str)`.
  - `Project { id, name, description, created_at_ms: i64, updated_at_ms: i64 }`
    and `Project::new(name, description, now_ms)`.
  - `Wristband { id, project_id, name, category, quantity, security_cut, qr_code: bool, sequential_number: bool, status, created_at_ms: i64, updated_at_ms: i64 }`
    and `Wristband::new(project_id, name, category, quantity, security_cut, qr_code, sequential_number, now_ms)`
    (status starts as `InProgress`).
  - For the scratch checks, `lib.rs` may expose these types under
    `#[doc(hidden)] pub mod __domain` only if needed; prefer checking through
    the Task 2 facade instead.

- [ ] **Step 1: Implement the domain types listed in Interfaces**

  `Cargo.toml` depends on `kemxtri-kernel` (path `../../kernel`) and
  `thiserror`; `lib.rs` declares `mod domain;`.

- [ ] **Step 2: Verify**

  - Run: `cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check`
    and expect no output.
  - **Checks** (run through the Task 2 facade once it exists; for now, read
    the code against them):
    - `"  Festival 2026 "` becomes `"Festival 2026"`; `"   "` gives
      `Empty { field: "name" }`.
    - `"é" × 120` is accepted; `"é" × 121` gives
      `TooLong { field: "name", max: 120 }`.
    - `"Festival Musik Ölé 🎉"` is accepted unchanged.
    - A description of 2,001 characters gives `TooLong { "description", 2000 }`.
    - Category `" VVIP "` becomes `"VVIP"`; 41 characters is rejected.
    - Quantity 1 and 100,000 are accepted; 0 and 100,001 give
      `OutOfRange { "quantity", 1, 100000 }`.
    - `" VIP "` and `"vip"` have the same `key()`.
    - `SecurityCut::parse("middle")` gives
      `UnknownValue { field: "security_cut", .. }`.
  - Grep that `domain/` uses none of the forbidden crates:
    `grep -rnE "serde|specta|rusqlite|tauri|std::(fs|net|process)|infrastructure::" crates/modules/projects/src/domain`
    must print nothing.

- [ ] **Step 3: Commit**

  Commit as `feat(projects): add project and wristband domain model`.

---

### Task 2: `projects` module — application facade and SQLite repository

**Files:**

- Create in `crates/modules/projects/src/`:
  - `application/{mod.rs,dto.rs,error.rs,ports.rs,facade.rs}`;
  - `infrastructure/{mod.rs,migrations.rs,sqlite.rs}`.
- Modify: `crates/modules/projects/src/lib.rs` and `Cargo.toml` (add
  `rusqlite`, `serde`, `specta`)

**Interfaces:**

- Consumes: Task 1 domain types and `kemxtri_kernel::clock::Clock`.
- Produces (public API of `kemxtri_projects`; `lib.rs` re-exports exactly
  these):
  - `pub const MODULE: &str = "projects";`
  - `pub fn migrations() -> &'static [(u32, &'static str)]`. Version 1 creates:
    - `projects_projects` with `id TEXT PK`, `name`, `description`,
      `created_at_ms`, `updated_at_ms`;
    - `projects_wristbands` with `id TEXT PK`,
      `project_id TEXT NOT NULL REFERENCES projects_projects(id) ON DELETE CASCADE`,
      `name`, `name_key`, `category`, `quantity` (CHECK 1..100000),
      `security_cut` (CHECK left/right), `qr_code`, `sequential_number` (CHECK
      0/1), `status` (CHECK of the 3 values), `created_at_ms` and
      `updated_at_ms`;
    - `UNIQUE (project_id, name_key)` and an index on `project_id`;
    - all tables are `STRICT`.
  - DTOs, all with
    `#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]`
    and `#[serde(rename_all = "camelCase")]`:
    - `ProjectInput { name: String, description: String }`
    - `ProjectDto { id: String, name: String, description: String, wristband_count: u32, created_at_ms: f64, updated_at_ms: f64 }`
    - `WristbandInput { name: String, category: String, quantity: u32, security_cut: SecurityCutDto, qr_code: bool, sequential_number: bool }`
    - `SecurityCutDto { Left, Right }`, serialized `"left"`/`"right"`.
    - `WristbandStatusDto { InProgress, ReadyToExport, Exported }`, serialized
      in snake_case.
    - `WristbandDto { id, project_id, project_name, name, category: String, quantity: u32, security_cut: SecurityCutDto, qr_code: bool, sequential_number: bool, status: WristbandStatusDto, created_at_ms: f64, updated_at_ms: f64 }`
    - `ProjectsOverview { active_projects: u32, wristbands_in_progress: u32 }`
  - `ProjectsError` (`thiserror`, `Debug`, `PartialEq`):
    - `Invalid { field: &'static str, message: String }`, mapped from
      `DomainError` with a readable message such as `"Name is required"` or
      `"Quantity must be between 1 and 100,000"`;
    - `NotFound { entity: &'static str, id: String }`, also used when an id
      string is not a UUID;
    - `DuplicateWristbandName { name: String }`;
    - `Storage(String)`.
  - The facade `pub struct Projects<'a>` with
    `Projects::new(conn: &'a rusqlite::Connection, clock: &'a dyn Clock)` and
    these methods, each returning `Result<_, ProjectsError>`:
    - `create_project(ProjectInput) -> ProjectDto`
    - `update_project(&str, ProjectInput) -> ProjectDto`
    - `delete_project(&str) -> ()`
    - `get_project(&str) -> ProjectDto`
    - `list_projects() -> Vec<ProjectDto>`, ordered by `updated_at_ms` desc,
      ties broken by name
    - `recent_projects(limit: u32) -> Vec<ProjectDto>`
    - `add_wristband(project_id: &str, WristbandInput) -> WristbandDto`
    - `update_wristband(&str, WristbandInput) -> WristbandDto`
    - `delete_wristband(&str) -> ()`
    - `get_wristband(&str) -> WristbandDto`
    - `list_wristbands(project_id: Option<&str>) -> Vec<WristbandDto>`, newest
      `updated_at_ms` first
    - `list_categories() -> Vec<String>`: distinct, case-insensitively, keeping
      the most recently used casing, sorted A→Z
    - `overview() -> ProjectsOverview`
  - Facade behavior:
    - any wristband change also sets its project's `updated_at_ms`;
    - **active project** = a project with no wristbands, or with at least one
      wristband whose status is not `exported`;
    - uniqueness of `name_key` is checked before writing; a unique-constraint
      violation from SQLite also maps to `DuplicateWristbandName`.
  - The `ProjectRepository` port lives in `application/ports.rs` (trait, crate
    private) and is implemented by
    `infrastructure::sqlite::SqliteProjectRepository<'a>(&'a Connection)`.

- [ ] **Step 1: Implement the migrations, repository, facade and error
      mapping listed in Interfaces**

  `lib.rs` exposes
  `pub use application::{dto::*, error::ProjectsError, facade::Projects};`
  together with `MODULE` and `migrations`.

- [ ] **Step 2: Verify**

  - Run: `cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check`
    and expect no output.
  - **Checks** (scratch Rust crate; use a fresh in-memory DB per case and the
    `vip(name)` input: category `"VVIP"`, quantity 500, Left, QR and No. on):
    1. `create_project(" Festival 2026 ", "Main stage")` at clock 10 returns
       name `"Festival 2026"`, `wristband_count` 0, `created_at_ms` 10.0, and
       `get_project` returns the same DTO.
    2. A blank project name gives `Invalid { field: "name", .. }`; a wristband
       with quantity 0 gives `Invalid { field: "quantity", .. }`.
    3. In project A, `vip(" VIP ")` succeeds, then `vip("vip")` gives
       `DuplicateWristbandName { name: "vip" }`. `vip("VIP")` in project B
       succeeds, and renaming A's wristband to `"VIP"` succeeds because it is
       itself.
    4. A project created at clock 1, with a wristband added at clock 5: the
       wristband has `project_name` `"F"` and status `InProgress`, and the
       project has `wristband_count` 1 and `updated_at_ms` 5.0.
    5. Deleting a project makes `get_wristband` give
       `NotFound { entity: "wristband", .. }`, and `list_wristbands(None)` is
       empty.
    6. `get_project("not-a-uuid")` and `add_wristband` on an unknown UUID give
       `NotFound { entity: "project", .. }`.
    7. Projects A at clock 1 and B at clock 2; a wristband with category
       `"crew"` is added to A at clock 3 and one with `"Crew"` to B at clock 4.
       Then `list_projects()` returns `["B", "A"]`, `recent_projects(1)` has
       length 1, `list_wristbands(None)[0]` is B's wristband,
       `list_wristbands(Some(A))` has length 1, and `list_categories()` is
       `["Crew"]`.
    8. Project A with one wristband plus an empty project gives
       `overview()` = `{ active_projects: 2, wristbands_in_progress: 1 }`.

- [ ] **Step 3: Commit**

  Commit as `feat(projects): add projects facade with SQLite repository`.

---

### Task 3: Composition root — commands, migrations, single instance

**Files:**

- Create in `apps/native/console/src-tauri/src/`: `commands/projects.rs`,
  `commands/dashboard.rs`, and `workflows/{mod.rs,dashboard.rs}`.
- Modify:
  - `apps/native/console/src-tauri/Cargo.toml`: add `kemxtri-projects` (path)
    and `tauri-plugin-single-instance = "2"`;
  - `src/db.rs`, `src/error.rs`, `src/ipc.rs`, `src/lib.rs`, and
    `commands/mod.rs`;
  - the regenerated `apps/native/console/src/lib/ipc/bindings.ts`.

**Interfaces:**

- Consumes: the Task 2 public API.
- Produces:
  - `all_migrations()` returns `[SYSTEM_MIGRATIONS, ModuleMigrations { module: kemxtri_projects::MODULE, steps: kemxtri_projects::migrations() }]`.
  - `CommandError` becomes **internally tagged**, `#[serde(tag = "kind")]`,
    and every variant carries a `message`:
    - `Database { message: String }`
    - `Validation { field: String, message: String }`
    - `NotFound { message: String }` (for example `"Project not found"`)
    - `Conflict { field: String, message: String }`
    - It implements `From<DbError>` and `From<ProjectsError>`;
      `DuplicateWristbandName` maps to
      `Conflict { field: "name", message: "A wristband named “…” already exists in this project" }`.
  - `commands::projects::with_projects<T>(state: &AppState, f: impl FnOnce(&Projects) -> Result<T, ProjectsError>) -> Result<T, CommandError>`
    locks the DB, builds `Projects::new(&conn, &SystemClock)`, and maps errors.
  - Async commands (`#[tauri::command] #[specta::specta]`, parameter
    `state: tauri::State<'_, AppState>`, return `Result<_, CommandError>`):
    `list_projects`, `recent_projects` (limit 5), `get_project(id)`,
    `create_project(input)`, `update_project(id, input)`,
    `delete_project(id)`, `list_wristbands(project_id: Option<String>)`,
    `get_wristband(id)`, `add_wristband(project_id, input)`,
    `update_wristband(id, input)`, `delete_wristband(id)`, `list_categories`,
    and `dashboard_overview`.
  - `workflows::dashboard::DashboardOverview { active_projects: u32, wristbands_in_progress: u32, codes_issued: u32, sheets_exported_last_30_days: u32, exports_per_day: Vec<DailyExports> }`
    and `DailyExports { date: String, sheets: u32, wristbands: u32 }`, both
    camelCase with `specta::Type`. In M1, `codes_issued = 0`,
    `sheets_exported_last_30_days = 0`, and `exports_per_day = []` until the
    `dataset` (M3) and `export` (M5) modules exist; doc-comment this on each
    field.
  - `run()` registers `tauri_plugin_single_instance::init` **as the first
    plugin**; its callback runs `unminimize()` + `set_focus()` on the `main`
    window.

- [ ] **Step 1: Implement the wiring listed in Interfaces**

  Register every new command in `specta_builder()`. Run `pnpm tauri dev` once
  so the debug build regenerates `bindings.ts`.

- [ ] **Step 2: Verify**

  - Run: `pnpm rust:lint && pnpm typecheck` and expect both to pass.
  - **Checks:**
    - In the scratch Rust crate: `serde_json::to_value(CommandError::from(DuplicateWristbandName))`
      has `kind` `"Conflict"` and `field` `"name"`, and `NotFound` serializes
      to exactly `{ "kind": "NotFound", "message": "Project not found" }`.
      If `CommandError` is not reachable from outside the crate, check the
      same through the CDP step below by triggering each error in the UI.
    - Through CDP on the running app, call `create_project` then
      `list_projects` via the generated bindings (for example
      `window.__TAURI_INTERNALS__.invoke`). Expect one project named
      `"Festival"`. Then restart the app and confirm it is still listed and
      `schema_migrations` contains `projects` v1 and `system` v1.
    - Second instance: with the app running, start
      `target\debug\kemxtri-console.exe` again. It must exit within a second,
      `tasklist | findstr kemxtri` must show one process, and the first window
      must come to the front.

- [ ] **Step 3: Commit**

  Commit as `feat(console): expose project and wristband commands`.

---

### Task 4: Frontend foundations — IPC helpers, queries, form rules

**Files:**

- Create in `apps/native/console/`:
  - `src/lib/ipc/errors.ts`;
  - `src/features/projects/{queries.ts,quantity.ts,schemas.ts,status.ts}`;
  - `src/features/dashboard/queries.ts`.
- Modify:
  - `apps/native/console/package.json`: add `@tanstack/react-form` (^1.33);
  - `src/main.tsx`:
    `new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })`;
  - `src/routes/__root.tsx`: `<Toaster theme="light" />`;
  - `apps/native/console/eslint.config.js`: `no-restricted-imports` for
    `@tauri-apps/api/core`, with an override that allows it in
    `src/lib/ipc/**`.

**Interfaces:**

- Consumes: the generated `commands` and types from `bindings.ts` (Task 3).
- Produces:
  - `errors.ts`:
    - `isCommandError(e: unknown): e is CommandError`
    - `commandErrorMessage(e: unknown): string`: the `message` of a
      `CommandError`, else `Error.message`, else `"Something went wrong"`
    - `fieldError(e: unknown, field: string): string | undefined` for
      `Validation`/`Conflict`
    - `isNotFound(e: unknown): boolean`
  - `quantity.ts`:
    - `QUANTITY_MIN = 1`, `QUANTITY_MAX = 100_000`.
    - `parseQuantity(text: string): { ok: true; value: number } | { ok: false; error: string }`.
      It accepts plain digits, or digits grouped by 3 with `.`, `,` or a space
      as the thousands separator, and rejects everything else.
    - `formatQuantity(n: number): string`, producing `10,000`.
  - `schemas.ts`:
    - `projectFormSchema`: zod object with `name` (trimmed, 1–120 chars) and
      `description` (≤ 2,000).
    - `wristbandFormSchema`: `name` (1–120), `category` (1–40), `quantity` (a
      string validated by `parseQuantity`), `securityCut` (`"left" | "right"`),
      `qrCode` and `sequentialNumber` (booleans).
    - `toWristbandInput(values): WristbandInput`, which throws when the
      quantity does not parse.
    - `WRISTBAND_DEFAULTS = { name: "", category: "", quantity: "", securityCut: "left", qrCode: true, sequentialNumber: true }`.
  - `status.ts`:
    - `type StatusTab = "all" | "in_progress" | "ready_to_export" | "exported"`;
    - `filterByStatus(rows, tab)` and `countByStatus(rows): Record<StatusTab, number>`;
    - `STATUS_LABELS = { in_progress: "In progress", ready_to_export: "Ready to export", exported: "Exported" }`.
  - `features/projects/queries.ts` (`queryOptions`, hierarchical keys):
    `projectsQuery` (`["projects"]`), `recentProjectsQuery`
    (`["projects", "recent"]`), `projectQuery(id)` (`["projects", id]`),
    `wristbandsQuery(projectId?)` (`["wristbands", projectId ?? "all"]`),
    `wristbandQuery(id)` (`["wristbands", "one", id]`), `categoriesQuery`
    (`["categories"]`), plus mutation hooks `useCreateProject`,
    `useUpdateProject`, `useDeleteProject`, `useAddWristband`,
    `useUpdateWristband`, `useDeleteWristband`. On success each invalidates
    `["projects"]`, `["wristbands"]`, `["categories"]` and `["dashboard"]`.
  - `features/dashboard/queries.ts`: `dashboardQuery` (`["dashboard"]`).

- [ ] **Step 1: Implement the modules listed in Interfaces**

  Then run `pnpm install`.

- [ ] **Step 2: Verify**

  - Run: `pnpm typecheck && pnpm lint` and expect 0 errors.
  - Temporarily import `@tauri-apps/api/core` in `src/routes/index.tsx`,
    confirm `pnpm lint` fails, then revert.
  - **Checks** (scratch `.mjs`, `node --experimental-strip-types`):
    - `parseQuantity` accepts `"10.000"`, `"10,000"`, `"10 000"` (all 10000),
      `"500"`, `"1"`, and `"100.000"` (100000).
    - It rejects `""`, `"abc"`, `"1e5"`, `"10.5"`, `"1.00"`, `"-3"`, `"0"`,
      `"100001"`, and `"100.001"`.
    - `formatQuantity(10000)` is `"10,000"`.
    - For `nf = { kind: "NotFound", message: "Project not found" }`:
      `isNotFound(nf)` is true and `commandErrorMessage(nf)` is
      `"Project not found"`.
    - `fieldError({ kind: "Conflict", field: "name", message: "Taken" }, "name")`
      is `"Taken"`.
    - `commandErrorMessage(new Error("boom"))` is `"boom"`, and
      `commandErrorMessage(42)` is `"Something went wrong"`.
    - With 2 `in_progress` rows and 1 `exported` row, `countByStatus` is
      `{ all: 3, in_progress: 2, ready_to_export: 0, exported: 1 }` and
      `filterByStatus(rows, "exported")` has length 1.
    - Schemas (from a script inside the console app folder so `zod` resolves):
      `projectFormSchema` rejects `"   "` and 121 × `"é"`.
      `toWristbandInput({ ...WRISTBAND_DEFAULTS, name: " VIP ", category: "VVIP", quantity: "10.000" })`
      equals `{ name: "VIP", category: "VVIP", quantity: 10000, securityCut: "left", qrCode: true, sequentialNumber: true }`,
      and quantity `"1.234.567"` throws.

- [ ] **Step 3: Commit**

  Commit as `feat(console): add IPC helpers, project queries and form rules`.

---

### Task 5: Projects pages, New Project dialog, sidebar and breadcrumbs

**Files:**

- Create:
  - `apps/native/console/src/routes/projects/route.tsx`: the layout for
    `/projects/*`; its loader returns `{ crumb: "Projects" }` and it renders
    `<Outlet/>`.
  - `apps/native/console/src/routes/projects/index.tsx`: the list page.
  - `apps/native/console/src/routes/projects/$projectId/route.tsx`: the layout
    for one project; its loader returns the project name as the crumb, and it
    owns the not-found handling.
  - `apps/native/console/src/routes/projects/$projectId/index.tsx`: the
    detail page.
  - In `apps/native/console/src/features/projects/`: `projects-table.tsx`,
    `new-project-dialog.tsx`, `project-form.tsx`,
    `delete-project-button.tsx`, and `crumb.ts`.
- Modify:
  - `src/components/app-sidebar.tsx`: the nav shows **Dashboard** and
    **Projects** only (Settings/Help/Search removed until they exist); Quick
    Create opens the New Project dialog; the documents section becomes
    "Recent projects". Keep the `KemxtriMark` brand.
  - `src/components/nav-main.tsx`: items become router `Link`s; the button
    reads "New Project" and the Inbox button is removed.
  - `src/components/nav-documents.tsx`: rename to `nav-recent-projects.tsx`;
    it uses `recentProjectsQuery`, has no dropdown, and shows `Empty`-style
    text when there are no projects.
  - `src/components/site-header.tsx`: render a `Breadcrumb` from route crumbs.
  - `src/routes/index.tsx`: the dashboard crumb.

**Interfaces:**

- Consumes: Task 4 queries, mutations, schemas and `isNotFound`.
- Produces:
  - `getCrumb(loaderData: unknown): string | undefined` in `crumb.ts`
    (returns the `crumb` only when it is a string).
  - Crumbs: `/` → `"Dashboard"`; `projects/route.tsx` → `"Projects"`;
    `projects/$projectId/route.tsx` → the project name, loaded with
    `queryClient.ensureQueryData(projectQuery(id))`.
  - `SiteHeader` maps `useMatches()` to the matches that have a crumb; every
    crumb except the last links to its match `pathname`. Examples: "Projects ›
    Festival 2026"; "Projects › Festival 2026 › New wristband".
  - When the `projects/$projectId/route.tsx` loader catches an error where
    `isNotFound(e)` is true, it throws `notFound()`; that route's
    `notFoundComponent` shows "Project not found" and a "Back to projects"
    link.
  - `<NewProjectDialog open onOpenChange />`: fields Name (required) and
    Description (textarea); the button reads "Create" and is **disabled while
    the mutation is pending**; on success it navigates to `/projects/$id`; on
    error it shows `fieldError(e, "name")` under Name.
  - `/projects`: a `ProjectsTable` (TanStack Table v9) with Name (a link),
    Description (truncated), Wristbands (count), and Updated
    (`toLocaleDateString("en-GB")`); a "New Project" button; empty state "No
    projects yet".
  - `/projects/$projectId`: header with name and description and an "Edit"
    toggle showing `ProjectForm` (Save/Cancel); `DeleteProjectButton`, an
    `AlertDialog` reading "Delete “{name}” and its {n} wristbands? This cannot
    be undone.", navigating to `/projects` on success. The wristbands section
    lands in Task 6.

- [ ] **Step 1: Implement the routes, components and sidebar changes**

  Then run `pnpm --filter console generate-routes`.

- [ ] **Step 2: Verify**

  - Run: `pnpm typecheck && pnpm lint && pnpm --filter console build`.
  - **Checks:**
    - Scratch `.mjs`: `getCrumb({ crumb: "Projects" })` is `"Projects"`, and
      `getCrumb(undefined)` and `getCrumb({ crumb: 3 })` are `undefined`.
    - CDP on the running app:
      1. Create "Festival 2026" via Quick Create; the page opens and the crumb
         reads exactly "Projects › Festival 2026".
      2. It appears under Recent projects.
      3. Edit its description and confirm it is saved.
      4. Delete it and confirm you are back on `/projects`.
      5. Navigate to `/projects/<deleted id>` and confirm "Project not found".

- [ ] **Step 3: Commit**

  Commit as `feat(console): add projects pages, new project dialog and breadcrumbs`.

---

### Task 6: Wristband forms and the wristbands table

**Files:**

- Create:
  - `apps/native/console/src/routes/projects/$projectId/wristbands/new.tsx`;
  - `apps/native/console/src/routes/projects/$projectId/wristbands/$wristbandId.tsx`;
  - in `apps/native/console/src/features/projects/`: `wristband-form.tsx`,
    `category-field.tsx`, `suggest-categories.ts`, `wristbands-table.tsx`, and
    `wristband-quick-view.tsx`.
- Modify: `apps/native/console/src/routes/projects/$projectId/index.tsx` (add
  the wristbands section)
- Note: wizard step routes (`…/$wristbandId/{artwork,data,merge,export}`)
  arrive with their milestones. In M1, `$wristbandId` is the settings page.

**Interfaces:**

- Consumes: Task 4 (`wristbandFormSchema`, `toWristbandInput`,
  `WRISTBAND_DEFAULTS`, `parseQuantity`, `formatQuantity`, `filterByStatus`,
  `countByStatus`, `STATUS_LABELS`, queries, mutations, `fieldError`) and Task 5
  (crumb convention, not-found pattern).
- Produces:
  - `suggestCategories(all: string[], typed: string, limit = 8): string[]`:
    case-insensitive prefix match on the trimmed input, keeping the order of
    `all`; it excludes an exact (case-insensitive) match of what is typed and
    returns `all.slice(0, limit)` when the input is empty.
  - `<WristbandForm defaultValues onSubmit submitLabel pending serverError />`,
    using TanStack Form with `wristbandFormSchema`:
    - **Name**.
    - **Category:** `CategoryField`, a text input with up to 8 suggestion
      chips from `categoriesQuery` (via `suggestCategories`); clicking a chip
      fills the field. The chips replace the spec's combobox popup on purpose.
    - **Quantity:** a text input with `inputMode="numeric"` and a live helper
      `= 10,000 wristbands` once it parses, or the parse error.
    - **Security cut:** a `ToggleGroup` with "Left"/"Right".
    - **Add-ons:** `Switch`es "QR code" and "Sequential number".
    - Submit is disabled while `pending`; server errors show per field via
      `fieldError`, otherwise as a form-level `FieldError`.
  - `new.tsx`: crumb "New wristband"; `useAddWristband`; on success navigate
    to `/projects/$projectId` with the toast `Wristband “{name}” added`.
  - `$wristbandId.tsx`: crumb = wristband name (loader uses `wristbandQuery`;
    not found shows "Wristband not found" with a link back);
    `useUpdateWristband` (toast "Saved"); a delete `AlertDialog`.
  - `<WristbandsTable rows showProject />` (TanStack Table v9):
    - tabs All / In progress / Ready to export / Exported, each with a count
      badge;
    - columns Wristband (opens `WristbandQuickView`), Project (only when
      `showProject`), Category (Badge), Qty (`formatQuantity`, right-aligned,
      `tabular-nums`), Security cut, Add-ons ("QR", "No." badges), Status
      (`STATUS_LABELS`), and Updated;
    - empty state "No wristbands yet".
  - `<WristbandQuickView row />`: a right-side `Drawer` listing every field
    read-only, with an "Open" button to
    `/projects/$projectId/wristbands/$wristbandId`.
  - The project page lists
    `WristbandsTable rows={wristbandsQuery(projectId)} showProject={false}`
    with an "Add wristband" button.

- [ ] **Step 1: Implement the routes and components listed in Interfaces**

- [ ] **Step 2: Verify**

  - Run: `pnpm typecheck && pnpm lint && pnpm --filter console build`.
  - **Checks:**
    - Scratch `.mjs` with `all = ["VVIP", "VIP", "Crew", "Festival", "vendor"]`:
      `suggestCategories(all, "v")` is `["VVIP", "VIP", "vendor"]`;
      `suggestCategories(all, " vip ")` is `[]`;
      `suggestCategories(all, "", 2)` is `["VVIP", "VIP"]`.
    - CDP on the running app:
      1. Add "VIP Day 1" · VVIP · `10.000` · Left · QR + No.; the table shows
         `10,000` and "In progress".
      2. Adding "vip day 1" to the same project shows under Name: "A
         wristband named “vip day 1” already exists in this project".
      3. The next form suggests the chip "VVIP".
      4. The quick view opens and "Open" goes to the edit page.
      5. Change Security cut to Right, Save, and confirm it persists after a
         reload.
      6. Delete the wristband; it disappears from the table.

- [ ] **Step 3: Commit**

  Commit as `feat(console): add wristband forms and wristbands table`.

---

### Task 7: Dashboard on live data and block cleanup

**Files:**

- Create: in `apps/native/console/src/features/dashboard/`:
  `section-cards.tsx`, `export-activity-chart.tsx`, and `series.ts`.
- Modify:
  - `apps/native/console/src/routes/index.tsx`;
  - `apps/native/console/eslint.config.js`: the block-file relaxation list
    covers only block files that remain;
  - `docs/DESIGN.md` §15.1a: note that the block's sample components were
    replaced by `features/dashboard`.
- Delete in `apps/native/console/src/components/`: `data-table.tsx`,
  `chart-area-interactive.tsx`, `section-cards.tsx`; and
  `apps/native/console/src/features/dashboard/sample-data.json`.

**Interfaces:**

- Consumes: `dashboardQuery`, `DashboardOverview`, `WristbandsTable`, and
  `wristbandsQuery()` for all projects.
- Produces:
  - `fillDays(data: DailyExports[], days: 7 | 30 | 90, today: string): DailyExports[]`
    in `series.ts`: exactly `days` entries ending at `today`, with missing
    dates filled with zeros.
  - `<SectionCards overview />`: four cards keeping the block's styling,
    without its trend badges:

    | Card                   | Value                      | Footer                                    |
    | ---------------------- | -------------------------- | ----------------------------------------- |
    | Active projects        | `activeProjects`           | "Projects with wristbands still to print" |
    | Wristbands in progress | `wristbandsInProgress`     | "Not yet exported"                        |
    | Codes issued           | `codesIssued`              | "Unique QR codes generated"               |
    | Sheets exported        | `sheetsExportedLast30Days` | "Last 30 days"                            |

  - `<ExportActivityChart data />`: the block's area chart for `sheets` and
    `wristbands` per day, keeping the 7/30/90-day toggle; with empty `data`
    it shows `Empty` with "No exports yet" / "Exported sheets will appear
    here."
  - `/`: `SectionCards`, `ExportActivityChart`, and
    `WristbandsTable rows={all wristbands} showProject`, with `Skeleton`s
    while loading.

- [ ] **Step 1: Implement `fillDays`, the components and the route; delete the
      block sample files**

- [ ] **Step 2: Verify**

  - Run:
    `pnpm typecheck && pnpm lint && pnpm --filter console build && grep -rn "sample-data\|data-table\|chart-area-interactive" apps/native/console/src`
    and expect the checks to pass and grep to print nothing.
  - **Checks:**
    - Scratch `.mjs`:
      `fillDays([{ date: "2026-11-20", sheets: 3, wristbands: 90 }], 7, "2026-11-23")`
      has length 7, first date `"2026-11-17"`, and `sheets: 3` on
      `"2026-11-20"`.
    - CDP: with one project and two wristbands, the cards show `1`, `2`, `0`,
      `0`; the chart shows "No exports yet"; the table lists both wristbands
      with their project name. Take a screenshot.

- [ ] **Step 3: Commit**

  Commit as `feat(console): show live projects data on the dashboard`.

---

### Task 8: Docs and the M1 gate

**Files:**

- Modify:
  - `README.md`: mention the new pages and the projects module in "Project
    structure" (`crates/modules/projects`).
  - The memory file
    `C:\Users\akbarerde\.claude\projects\d--Projects-kemxtri\memory\kemxtri-project-status.md`:
    record that M1 is done (not in the repo).

- [ ] **Step 1: Update the docs**

- [ ] **Step 2: Run the full gate**

  Run: `pnpm format && pnpm rust:lint && pnpm turbo run typecheck lint build --force`
  and expect every command to pass and a second `pnpm format` to change
  nothing. Confirm `git ls-files | grep -iE "\.test\.|/tests/|vitest"` prints
  nothing and no `#[cfg(test)]` exists in `crates/` or `apps/`.

- [ ] **Step 3: Persistence check**

  1. `pnpm tauri dev`: create a project with a wristband, then close the app.
  2. Relaunch it.
  3. Expect the project, the wristband and the dashboard counts unchanged.

- [ ] **Step 4: Commit**

  Commit as `docs: document M1 projects and wristbands`.
