# M1 Projects & Wristbands Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Operators can create, edit and delete projects and their wristbands
(Name, Category, Quantity, security cut, add-ons). The `dashboard-01` shell
shows live data instead of samples.

**Architecture:**

- **Module crate.** A new `crates/modules/projects` crate (`kemxtri-projects`)
  holds a pure `domain`, an `application` layer (a `Projects` facade, DTOs and a
  repository port) and an `infrastructure` layer (the SQLite repository and
  migrations).
- **Composition root.** `apps/native/console/src-tauri` registers the module's
  migrations and exposes **async** tauri-specta commands. A read-only
  `dashboard_overview` workflow sits here too.
- **Frontend.** Per-module features live under `apps/native/console/src/features/`.
  They use TanStack Query for data and mutations and TanStack Form for forms;
  routing is file-based.

**Tech Stack:**

- Rust: rusqlite 0.43, tauri 2.12, tauri-specta 2.0.0-rc.29,
  tauri-plugin-single-instance 2.5.
- Frontend: React 19, TanStack Router, Query, Form 1.x and Table 9, zod 4,
  Vitest.

**Spec:** `docs/superpowers/specs/2026-11-23-wristband-vdp-design.md`. The
relevant sections are "Domain decisions", "Clean-architecture rules", "IPC &
frontend", "App shell: shadcn block `dashboard-01`", and milestone M1. Read the
M0 plan (`docs/superpowers/plans/2026-11-23-m0-foundation.md`) for the existing
`db`, `ipc`, `commands`, and `state` modules.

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
- **Clean architecture:**
  - the module's `domain/` must pass `crates/architecture-tests` (no serde,
    rusqlite, tauri, `std::fs`…);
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
  - Never import `@tauri-apps/api/core` outside `apps/native/console/src/lib/ipc/`.
    An ESLint rule enforces this.
  - UI copy is English. Format quantities with `Intl.NumberFormat("en-US")`,
    for example `10,000`.
- **Versions and commits:**
  - Exact pins from M0 stay: `specta =2.0.0-rc.28`,
    `tauri-specta =2.0.0-rc.29`, `specta-typescript =0.0.15`, Tauri 2 only.
  - Conventional Commits, each ending with
    `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Toolchain:** add `rust-version = "1.90"` to `[workspace.package]`.

## Review Focus

1. **Quantity typed with Indonesian thousand separators.** An operator types
   `10.000` meaning ten thousand.
   - Expected: it is read as 10,000, never as 10.
   - `10.5`, `1e5`, `-3` and `0` are rejected with a clear message.
   - _Test:_ Task 4, `parseQuantity` cases.
2. **Names that are whitespace or non-ASCII.** `"   "` is rejected, while
   `"Festival Musik Ölé 🎉"` is accepted. The 120-character limit counts
   characters, not bytes. _Test:_ Task 1,
   `name_limits_count_unicode_characters`.
3. **The same wristband name with different case or spacing.** `" VIP "` and
   `"vip"` in one project are duplicates; the same name in another project is
   fine. _Test:_ Task 2, `wristband_names_are_unique_per_project_ignoring_case`.
4. **A stale link to a deleted project or wristband,** for example from Recent
   projects or browser history.
   - Expected: a "not found" page with a way back, not a crash or an endless
     skeleton.
   - _Test:_ Task 4, `isNotFound` cases, and the route `notFoundComponent`
     check in Task 5.
5. **The app launched a second time while it is already open.**
   - Expected: the existing window is focused and no second writer starts.
   - _Test:_ the Task 3 manual check, which launches the exe twice and expects
     one process.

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
  - `ProjectName::parse(&str) -> Result<ProjectName, DomainError>`
    (`field = "name"`, max 120) and `Description::parse(&str)`
    (`field = "description"`, max 2000; empty is allowed).
  - `WristbandName::parse` (`"name"`, max 120), `Category::parse`
    (`"category"`, max 40), and `Quantity::new(u32)` (`"quantity"`,
    1..=100_000).
  - Each of those has `as_str()` / `get()`. `WristbandName::key(&self) -> String`
    returns the trimmed, lowercased value used for uniqueness.
  - `SecurityCut { Left, Right }` with `as_str()` (`"left"`/`"right"`) and
    `parse(&str)`.
  - `WristbandStatus { InProgress, ReadyToExport, Exported }` with `as_str()`
    (`"in_progress"`/`"ready_to_export"`/`"exported"`) and `parse(&str)`.
  - `Project { id, name, description, created_at_ms: i64, updated_at_ms: i64 }`
    and `Project::new(name, description, now_ms) -> Project`.
  - `Wristband { id, project_id, name, category, quantity, security_cut, qr_code: bool, sequential_number: bool, status, created_at_ms: i64, updated_at_ms: i64 }`
    and
    `Wristband::new(project_id, name, category, quantity, security_cut, qr_code, sequential_number, now_ms) -> Wristband`
    (status starts as `InProgress`).

- [ ] **Step 1: Write the failing tests** (in `domain/*.rs`, `#[cfg(test)]`)

```rust
#[test] fn project_name_is_trimmed_and_required() {
    assert_eq!(ProjectName::parse("  Festival 2026 ").unwrap().as_str(), "Festival 2026");
    assert_eq!(ProjectName::parse("   "), Err(DomainError::Empty { field: "name" }));
}
#[test] fn name_limits_count_unicode_characters() {
    assert!(ProjectName::parse(&"é".repeat(120)).is_ok());
    assert_eq!(ProjectName::parse(&"é".repeat(121)), Err(DomainError::TooLong { field: "name", max: 120 }));
    assert_eq!(WristbandName::parse("Festival Musik Ölé 🎉").unwrap().as_str(), "Festival Musik Ölé 🎉");
}
#[test] fn description_may_be_empty_but_not_too_long() {
    assert_eq!(Description::parse("").unwrap().as_str(), "");
    assert_eq!(Description::parse(&"a".repeat(2001)), Err(DomainError::TooLong { field: "description", max: 2000 }));
}
#[test] fn category_is_required_and_short() {
    assert_eq!(Category::parse(" VVIP ").unwrap().as_str(), "VVIP");
    assert_eq!(Category::parse(&"a".repeat(41)), Err(DomainError::TooLong { field: "category", max: 40 }));
}
#[test] fn quantity_bounds() {
    assert!(Quantity::new(1).is_ok() && Quantity::new(100_000).is_ok());
    for bad in [0, 100_001] {
        assert_eq!(Quantity::new(bad), Err(DomainError::OutOfRange { field: "quantity", min: 1, max: 100_000 }));
    }
}
#[test] fn wristband_name_key_ignores_case_and_spaces() {
    assert_eq!(WristbandName::parse(" VIP ").unwrap().key(), WristbandName::parse("vip").unwrap().key());
}
#[test] fn enums_round_trip_their_storage_strings() {
    assert_eq!(SecurityCut::parse("right").unwrap().as_str(), "right");
    assert_eq!(WristbandStatus::parse("ready_to_export").unwrap(), WristbandStatus::ReadyToExport);
    assert!(matches!(SecurityCut::parse("middle"), Err(DomainError::UnknownValue { field: "security_cut", .. })));
}
#[test] fn new_wristband_starts_in_progress() {
    let w = Wristband::new(ProjectId::new(), WristbandName::parse("VIP Day 1").unwrap(), Category::parse("VVIP").unwrap(),
        Quantity::new(500).unwrap(), SecurityCut::Left, true, true, 42);
    assert_eq!((w.status, w.created_at_ms, w.updated_at_ms), (WristbandStatus::InProgress, 42, 42));
}
```

- [ ] **Step 2: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-projects`
  Expected: compile errors because the types are missing.

- [ ] **Step 3: Implement the domain types listed in Interfaces**

  - `lib.rs` declares `mod domain;`, kept private.
  - `Cargo.toml` depends on `kemxtri-kernel` (path
    `../../kernel`) and `thiserror`.

- [ ] **Step 4: Verify**

  Run: `cargo test -p kemxtri-projects && cargo test -p kemxtri-architecture-tests && cargo clippy --workspace --all-targets -- -D warnings`
  Expected: 8 domain tests pass, the architecture tests pass, and there are no
  warnings.

- [ ] **Step 5: Commit**

  Commit as `feat(projects): add project and wristband domain model`.

---

### Task 2: `projects` module — application facade and SQLite repository

**Files:**

- Create in `crates/modules/projects/src/`:
  - `application/{mod.rs,dto.rs,error.rs,ports.rs,facade.rs}`;
  - `infrastructure/{mod.rs,migrations.rs,sqlite.rs}`.
- Modify: `crates/modules/projects/src/lib.rs` and `Cargo.toml` (add
  `rusqlite`, `serde`, `specta`, plus the dev dependency `tempfile`)

**Interfaces:**

- Consumes: Task 1 domain types and `kemxtri_kernel::clock::{Clock, FixedClock}`.
- Produces (public API of `kemxtri_projects`; `lib.rs` re-exports exactly
  these):
  - `pub const MODULE: &str = "projects";`
  - `pub fn migrations() -> &'static [(u32, &'static str)]`. Version 1 creates:
    - `projects_projects` with `id TEXT PK`, `name`, `description`,
      `created_at_ms`, `updated_at_ms`;
    - `projects_wristbands` with `id TEXT PK`,
      `project_id TEXT NOT NULL REFERENCES projects_projects(id) ON DELETE CASCADE`,
      `name`, `name_key`, `category`, `quantity` (CHECK 1..100000),
      `security_cut` (CHECK left/right), `qr_code`, `sequential_number`
      (CHECK 0/1), `status` (CHECK of the 3 values), `created_at_ms` and
      `updated_at_ms`;
    - `UNIQUE (project_id, name_key)` and an index on `project_id`;
    - all tables are `STRICT`.
  - DTOs, all with
    `#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]`
    and `#[serde(rename_all = "camelCase")]`:
    - `ProjectInput { name: String, description: String }`
    - `ProjectDto { id: String, name: String, description: String, wristband_count: u32, created_at_ms: f64, updated_at_ms: f64 }`
    - `WristbandInput { name: String, category: String, quantity: u32, security_cut: SecurityCutDto, qr_code: bool, sequential_number: bool }`
    - `SecurityCutDto { Left, Right }`, serialized as `"left"`/`"right"`.
    - `WristbandStatusDto { InProgress, ReadyToExport, Exported }`, serialized
      in snake_case.
    - `WristbandDto { id, project_id, project_name, name, category: String, quantity: u32, security_cut: SecurityCutDto, qr_code: bool, sequential_number: bool, status: WristbandStatusDto, created_at_ms: f64, updated_at_ms: f64 }`
    - `ProjectsOverview { active_projects: u32, wristbands_in_progress: u32 }`
  - `ProjectsError` (`thiserror`, `Debug`, `PartialEq`):
    - `Invalid { field: &'static str, message: String }`, mapped from
      `DomainError`; `message` is human-readable, e.g.
      `"Name is required"` or `"Quantity must be between 1 and 100,000"`;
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
  - Behavior of the facade:
    - Any wristband change also sets its project's `updated_at_ms`.
    - **Active project** = a project with no wristbands, or with at least one
      wristband whose status is not `exported`.
  - The `ProjectRepository` port lives in `application/ports.rs` (trait, crate
    private) and is implemented by `infrastructure::sqlite::SqliteProjectRepository<'a>(&'a Connection)`.
    The facade owns the use-case logic (validation, uniqueness, timestamps)
    and calls the port.
  - Test helper: `#[cfg(test)] fn test_db() -> rusqlite::Connection` opens an
    in-memory database, enables `PRAGMA foreign_keys=ON`, and runs every
    `migrations()` step with `execute_batch`.

- [ ] **Step 1: Write the failing tests** (`application/facade.rs`, `#[cfg(test)]`, against `test_db()` + `FixedClock`)

```rust
fn vip(name: &str) -> WristbandInput { WristbandInput { name: name.into(), category: "VVIP".into(), quantity: 500,
    security_cut: SecurityCutDto::Left, qr_code: true, sequential_number: true } }

#[test] fn create_and_get_project_trims_input() {
    let db = test_db(); let p = Projects::new(&db, &FixedClock(10));
    let created = p.create_project(ProjectInput { name: " Festival 2026 ".into(), description: "Main stage".into() }).unwrap();
    assert_eq!((created.name.as_str(), created.wristband_count, created.created_at_ms), ("Festival 2026", 0, 10.0));
    assert_eq!(p.get_project(&created.id).unwrap(), created);
}
#[test] fn invalid_input_reports_the_field() {
    let db = test_db(); let p = Projects::new(&db, &FixedClock(1));
    assert!(matches!(p.create_project(ProjectInput { name: "  ".into(), description: "".into() }),
        Err(ProjectsError::Invalid { field: "name", .. })));
    let proj = p.create_project(ProjectInput { name: "F".into(), description: "".into() }).unwrap();
    let mut w = vip("VIP"); w.quantity = 0;
    assert!(matches!(p.add_wristband(&proj.id, w), Err(ProjectsError::Invalid { field: "quantity", .. })));
}
#[test] fn wristband_names_are_unique_per_project_ignoring_case() {
    let db = test_db(); let p = Projects::new(&db, &FixedClock(1));
    let a = p.create_project(ProjectInput { name: "A".into(), description: "".into() }).unwrap();
    let b = p.create_project(ProjectInput { name: "B".into(), description: "".into() }).unwrap();
    let first = p.add_wristband(&a.id, vip(" VIP ")).unwrap();
    assert_eq!(p.add_wristband(&a.id, vip("vip")), Err(ProjectsError::DuplicateWristbandName { name: "vip".into() }));
    assert!(p.add_wristband(&b.id, vip("VIP")).is_ok());
    assert!(p.update_wristband(&first.id, vip("VIP")).is_ok(), "renaming to itself is not a duplicate");
}
#[test] fn adding_a_wristband_bumps_the_project_and_counts() {
    let db = test_db();
    let proj = Projects::new(&db, &FixedClock(1)).create_project(ProjectInput { name: "F".into(), description: "".into() }).unwrap();
    let w = Projects::new(&db, &FixedClock(5)).add_wristband(&proj.id, vip("VIP")).unwrap();
    let p = Projects::new(&db, &FixedClock(9));
    assert_eq!((w.project_name.as_str(), w.status.clone()), ("F", WristbandStatusDto::InProgress));
    let fetched = p.get_project(&proj.id).unwrap();
    assert_eq!((fetched.wristband_count, fetched.updated_at_ms), (1, 5.0));
}
#[test] fn deleting_a_project_removes_its_wristbands() {
    let db = test_db(); let p = Projects::new(&db, &FixedClock(1));
    let proj = p.create_project(ProjectInput { name: "F".into(), description: "".into() }).unwrap();
    let w = p.add_wristband(&proj.id, vip("VIP")).unwrap();
    p.delete_project(&proj.id).unwrap();
    assert!(matches!(p.get_wristband(&w.id), Err(ProjectsError::NotFound { entity: "wristband", .. })));
    assert!(p.list_wristbands(None).unwrap().is_empty());
}
#[test] fn unknown_or_malformed_ids_are_not_found() {
    let db = test_db(); let p = Projects::new(&db, &FixedClock(1));
    assert!(matches!(p.get_project("not-a-uuid"), Err(ProjectsError::NotFound { entity: "project", .. })));
    assert!(matches!(p.add_wristband("0190a0a0-0000-7000-8000-000000000000", vip("VIP")),
        Err(ProjectsError::NotFound { entity: "project", .. })));
}
#[test] fn lists_are_ordered_and_categories_distinct() {
    let db = test_db();
    let a = Projects::new(&db, &FixedClock(1)).create_project(ProjectInput { name: "A".into(), description: "".into() }).unwrap();
    let b = Projects::new(&db, &FixedClock(2)).create_project(ProjectInput { name: "B".into(), description: "".into() }).unwrap();
    let mut crew = vip("Crew"); crew.category = "crew".into();
    Projects::new(&db, &FixedClock(3)).add_wristband(&a.id, crew).unwrap();
    let mut crew2 = vip("Crew 2"); crew2.category = "Crew".into();
    Projects::new(&db, &FixedClock(4)).add_wristband(&b.id, crew2).unwrap();
    let p = Projects::new(&db, &FixedClock(5));
    assert_eq!(p.list_projects().unwrap().iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["B", "A"]);
    assert_eq!(p.recent_projects(1).unwrap().len(), 1);
    assert_eq!(p.list_wristbands(None).unwrap()[0].name, "Crew 2");
    assert_eq!(p.list_wristbands(Some(&a.id)).unwrap().len(), 1);
    assert_eq!(p.list_categories().unwrap(), vec!["Crew".to_string()]);
}
#[test] fn overview_counts_active_projects_and_in_progress_wristbands() {
    let db = test_db(); let p = Projects::new(&db, &FixedClock(1));
    let a = p.create_project(ProjectInput { name: "A".into(), description: "".into() }).unwrap();
    p.create_project(ProjectInput { name: "Empty".into(), description: "".into() }).unwrap();
    p.add_wristband(&a.id, vip("VIP")).unwrap();
    assert_eq!(p.overview().unwrap(), ProjectsOverview { active_projects: 2, wristbands_in_progress: 1 });
}
```

- [ ] **Step 2: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-projects`
  Expected: compile errors because `Projects`, the DTOs and `test_db` are
  missing.

- [ ] **Step 3: Implement the migrations, the SQLite repository, the facade,
      and the error mapping listed in Interfaces**

  - **Duplicate names:** the facade checks `name_key` uniqueness through the
    port before writing. The `UNIQUE` constraint is the backstop: map a
    unique-constraint violation to `DuplicateWristbandName`.
  - **Exports:** `lib.rs` exposes
    `pub use application::{dto::*, error::ProjectsError, facade::Projects};`
    together with `MODULE` and `migrations`.

- [ ] **Step 4: Verify**

  Run: `cargo test -p kemxtri-projects && cargo test -p kemxtri-architecture-tests && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check`
  Expected: 16 tests in the crate pass, the architecture tests pass, and
  everything is clean.

- [ ] **Step 5: Commit**

  Commit as `feat(projects): add projects facade with SQLite repository`.

---

### Task 3: Composition root — commands, migrations, single instance

**Files:**

- Create in `apps/native/console/src-tauri/src/`:
  - `commands/projects.rs` and `commands/dashboard.rs`;
  - `workflows/{mod.rs,dashboard.rs}`.
- Modify:
  - `apps/native/console/src-tauri/Cargo.toml`: add `kemxtri-projects` (path) and
    `tauri-plugin-single-instance = "2"`;
  - `src/db.rs`, `src/error.rs`, `src/ipc.rs`, `src/lib.rs`, and
    `commands/mod.rs`;
  - the regenerated `apps/native/console/src/lib/ipc/bindings.ts`.

**Interfaces:**

- Consumes: `kemxtri_projects::{Projects, ProjectsError, MODULE, migrations, ProjectInput, ProjectDto, WristbandInput, WristbandDto, ProjectsOverview}` (Task 2).
- Produces:
  - `all_migrations()` returns `[SYSTEM_MIGRATIONS, ModuleMigrations { module: kemxtri_projects::MODULE, steps: kemxtri_projects::migrations() }]`.
  - `CommandError` becomes **internally tagged**, `#[serde(tag = "kind")]`,
    and every variant carries a `message`:
    - `Database { message: String }`
    - `Validation { field: String, message: String }`
    - `NotFound { message: String }`
    - `Conflict { field: String, message: String }`
    - It implements `From<DbError>` and `From<ProjectsError>`, where
      `DuplicateWristbandName` maps to
      `Conflict { field: "name", message: "A wristband named “…” already exists in this project" }`.
  - `commands::projects::with_projects<T>(state: &AppState, f: impl FnOnce(&Projects) -> Result<T, ProjectsError>) -> Result<T, CommandError>`
    locks the DB, builds `Projects::new(&conn, &SystemClock)`, and maps the
    errors.
  - Async commands, each with `#[tauri::command] #[specta::specta]`, the
    parameter `state: tauri::State<'_, AppState>`, and the return type
    `Result<_, CommandError>`:
    - `list_projects() -> Vec<ProjectDto>`
    - `recent_projects() -> Vec<ProjectDto>` (limit 5)
    - `get_project(id: String) -> ProjectDto`
    - `create_project(input: ProjectInput) -> ProjectDto`
    - `update_project(id: String, input: ProjectInput) -> ProjectDto`
    - `delete_project(id: String) -> ()`
    - `list_wristbands(project_id: Option<String>) -> Vec<WristbandDto>`
    - `get_wristband(id: String) -> WristbandDto`
    - `add_wristband(project_id: String, input: WristbandInput) -> WristbandDto`
    - `update_wristband(id: String, input: WristbandInput) -> WristbandDto`
    - `delete_wristband(id: String) -> ()`
    - `list_categories() -> Vec<String>`
    - `dashboard_overview() -> DashboardOverview`
  - `workflows::dashboard::DashboardOverview { active_projects: u32, wristbands_in_progress: u32, codes_issued: u32, sheets_exported_last_30_days: u32, exports_per_day: Vec<DailyExports> }`
    and `DailyExports { date: String, sheets: u32, wristbands: u32 }`, both
    camelCase with `specta::Type`.
    - In M1, `codes_issued = 0`, `sheets_exported_last_30_days = 0`, and
      `exports_per_day = []`, until the `dataset` (M3) and `export` (M5)
      modules exist. Doc-comment this on each field.
  - `run()` registers `tauri_plugin_single_instance::init` **as the first
    plugin**. Its callback runs `unminimize()` + `set_focus()` on the `main`
    window.

- [ ] **Step 1: Write the failing tests**

```rust
// db.rs
#[test] fn all_migrations_include_projects() {
    let tmp = tempfile::tempdir().unwrap();
    let mut c = open_database(&tmp.path().join("k.db")).unwrap();
    migrate(&mut c, &all_migrations(), &FixedClock(1)).unwrap();
    assert_eq!(applied_migrations(&c).unwrap(), vec![
        AppliedMigration { module: "projects".into(), version: 1 }, AppliedMigration { module: "system".into(), version: 1 }]);
}
// commands/projects.rs
#[test] fn projects_survive_reopening_the_database() {
    let tmp = tempfile::tempdir().unwrap(); let path = tmp.path().join("kemxtri.db");
    let state = |c| AppState { db: Mutex::new(c), data_dir: tmp.path().to_path_buf() };
    let mut c = open_database(&path).unwrap(); migrate(&mut c, &all_migrations(), &FixedClock(1)).unwrap();
    let created = with_projects(&state(c), |p| p.create_project(ProjectInput { name: "Festival".into(), description: "".into() })).unwrap();
    let reopened = state(open_database(&path).unwrap());
    assert_eq!(with_projects(&reopened, |p| p.list_projects()).unwrap(), vec![created]);
}
#[test] fn errors_map_to_tagged_command_errors() {
    let e = CommandError::from(ProjectsError::DuplicateWristbandName { name: "VIP".into() });
    assert_eq!(serde_json::to_value(&e).unwrap()["kind"], "Conflict");
    assert_eq!(serde_json::to_value(&e).unwrap()["field"], "name");
    let nf = CommandError::from(ProjectsError::NotFound { entity: "project", id: "x".into() });
    assert_eq!(serde_json::to_value(&nf).unwrap(), serde_json::json!({ "kind": "NotFound", "message": "Project not found" }));
}
// ipc.rs — extend the M0 mock-runtime pattern
#[test] fn create_then_list_projects_round_trips_over_ipc() { /* invoke "create_project" with body
   {"input":{"name":"Festival","description":""}}, then "list_projects"; assert one project named "Festival" */ }
```

- [ ] **Step 2: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-console`
  Expected: compile errors because `with_projects` is missing and
  `CommandError` has the wrong shape.

- [ ] **Step 3: Implement the wiring listed in Interfaces**

  - Register every new command in `specta_builder_for`.
  - **Update the three M0 tests that assert the schema list:**
    `second_connection_can_read_while_first_is_open`,
    `app_info_reports_version_data_dir_and_schema`, and
    `app_info_round_trips_over_ipc`. Each now expects
    `[projects v1, system v1]`, ordered by module name.
  - Regenerate the bindings with
    `UPDATE_BINDINGS=1 cargo test -p kemxtri-console bindings_are_up_to_date`.

- [ ] **Step 4: Verify**

  Run: `pnpm rust:test && pnpm rust:lint && pnpm typecheck`
  Expected: everything passes. Note that `app-info-footer.tsx` still
  typechecks; only the error type's shape changed.

  Then do the manual check:
  1. Run `pnpm tauri dev`.
  2. In a second terminal, run `target\debug\kemxtri-console.exe`.
  3. Expected: the second process exits within a second, so
     `tasklist | findstr kemxtri` shows one process, and the first window
     comes to the front.

- [ ] **Step 5: Commit**

  Commit as `feat(console): expose project and wristband commands`.

---

### Task 4: Frontend foundations — Vitest, IPC helpers, queries, form rules

**Files:**

- Create in `apps/native/console/`:
  - `vitest.config.ts`;
  - `src/lib/ipc/errors.ts` and `src/lib/ipc/errors.test.ts`;
  - `src/features/projects/{queries.ts,quantity.ts,quantity.test.ts,schemas.ts,schemas.test.ts,status.ts,status.test.ts}`;
  - `src/features/dashboard/queries.ts`.
- Modify:
  - `apps/native/console/package.json`: add the dev dependency `vitest` (latest 5.x),
    the dependency `@tanstack/react-form` (^1.33), and the script
    `"test": "vitest run"`;
  - `turbo.json` and the root `package.json` already have the `test`
    task and script (added with the brand components); nothing to change;
  - `src/main.tsx`: `new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } })`;
  - `src/routes/__root.tsx`: `<Toaster theme="light" />`;
  - `apps/native/console/eslint.config.js`: `no-restricted-imports` for
    `@tauri-apps/api/core`, with an override that allows it in
    `src/lib/ipc/**`.

**Interfaces:**

- Consumes: the generated `commands` and types from `bindings.ts` (Task 3).
- Produces:
  - `errors.ts`:
    - `isCommandError(e: unknown): e is CommandError`
    - `commandErrorMessage(e: unknown): string`. It returns the `message` of a
      `CommandError`, else `Error.message`, else `"Something went wrong"`.
    - `fieldError(e: unknown, field: string): string | undefined`, for
      `Validation`/`Conflict` with a matching field.
    - `isNotFound(e: unknown): boolean`
  - `quantity.ts`:
    - `QUANTITY_MIN = 1` and `QUANTITY_MAX = 100_000`.
    - `parseQuantity(text: string): { ok: true; value: number } | { ok: false; error: string }`.
      It accepts plain digits, or digits grouped by 3 with `.`, `,` or a space
      as the thousands separator. It rejects everything else.
    - `formatQuantity(n: number): string`, which produces `10,000`.
  - `schemas.ts`:
    - `projectFormSchema`, a zod object with `name` (trimmed, 1–120 chars) and
      `description` (≤ 2,000).
    - `wristbandFormSchema`, a zod object with `name` (1–120), `category`
      (1–40), `quantity` (a string validated by `parseQuantity`),
      `securityCut` (`"left" | "right"`), `qrCode` (boolean) and
      `sequentialNumber` (boolean).
    - `toWristbandInput(values): WristbandInput`.
    - `WRISTBAND_DEFAULTS = { name: "", category: "", quantity: "", securityCut: "left", qrCode: true, sequentialNumber: true }`.
  - `status.ts`:
    - `type StatusTab = "all" | "in_progress" | "ready_to_export" | "exported"`.
    - `filterByStatus(rows: WristbandDto[], tab: StatusTab): WristbandDto[]`.
    - `countByStatus(rows): Record<StatusTab, number>`.
    - `STATUS_LABELS = { in_progress: "In progress", ready_to_export: "Ready to export", exported: "Exported" }`.
  - `features/projects/queries.ts`, built with `queryOptions` and
    hierarchical keys:
    - `projectsQuery` (`["projects"]`);
    - `recentProjectsQuery` (`["projects", "recent"]`);
    - `projectQuery(id)` (`["projects", id]`);
    - `wristbandsQuery(projectId?)` (`["wristbands", projectId ?? "all"]`);
    - `wristbandQuery(id)` (`["wristbands", "one", id]`);
    - `categoriesQuery` (`["categories"]`).
    - Mutation hooks: `useCreateProject`, `useUpdateProject`,
      `useDeleteProject`, `useAddWristband`, `useUpdateWristband`, and
      `useDeleteWristband`. On success each invalidates `["projects"]`,
      `["wristbands"]`, `["categories"]` and `["dashboard"]`.
  - `features/dashboard/queries.ts`: `dashboardQuery` (`["dashboard"]`).

- [ ] **Step 1: Write the failing tests**

```ts
// quantity.test.ts
it.each([
  ["10.000", 10000],
  ["10,000", 10000],
  ["10 000", 10000],
  ["500", 500],
  ["1", 1],
  ["100.000", 100000],
])("parses %s", (text, value) =>
  expect(parseQuantity(text)).toEqual({ ok: true, value })
)
it.each(["", "abc", "1e5", "10.5", "1.00", "-3", "0", "100001", "100.001"])(
  "rejects %s",
  (text) => expect(parseQuantity(text).ok).toBe(false)
)
it("formats with en-US grouping", () =>
  expect(formatQuantity(10000)).toBe("10,000"))
// errors.test.ts
const nf = { kind: "NotFound", message: "Project not found" }
it("reads command errors", () => {
  expect(isNotFound(nf)).toBe(true)
  expect(commandErrorMessage(nf)).toBe("Project not found")
  expect(
    fieldError({ kind: "Conflict", field: "name", message: "Taken" }, "name")
  ).toBe("Taken")
  expect(commandErrorMessage(new Error("boom"))).toBe("boom")
  expect(commandErrorMessage(42)).toBe("Something went wrong")
})
// schemas.test.ts
it("rejects blank and overlong names", () => {
  expect(
    projectFormSchema.safeParse({ name: "   ", description: "" }).success
  ).toBe(false)
  expect(
    projectFormSchema.safeParse({ name: "é".repeat(121), description: "" })
      .success
  ).toBe(false)
})
it("maps form values to the IPC input", () =>
  expect(
    toWristbandInput({
      ...WRISTBAND_DEFAULTS,
      name: " VIP ",
      category: "VVIP",
      quantity: "10.000",
    })
  ).toEqual({
    name: "VIP",
    category: "VVIP",
    quantity: 10000,
    securityCut: "left",
    qrCode: true,
    sequentialNumber: true,
  }))
// status.test.ts
it("filters and counts by status tab", () => {
  /* 2 in_progress + 1 exported rows:
  countByStatus → { all: 3, in_progress: 2, ready_to_export: 0, exported: 1 }; filterByStatus(rows, "exported").length === 1 */
})
```

- [ ] **Step 2: Run the tests and confirm they fail**

  Run: `pnpm install && pnpm --filter console test`
  Expected: failures because the modules are missing.

- [ ] **Step 3: Implement the modules listed in Interfaces**

  `vitest.config.ts` uses `resolve: { tsconfigPaths: true }` and
  `test: { include: ["src/**/*.test.ts"] }`, without the router plugin.

- [ ] **Step 4: Verify**

  Run: `pnpm --filter console test && pnpm typecheck && pnpm lint`
  Expected: every Vitest case passes, typecheck passes, and lint has 0 errors.
  Also check that importing `@tauri-apps/api/core` in `src/routes/index.tsx`
  makes lint fail; revert that probe afterwards.

- [ ] **Step 5: Commit**

  Commit as `feat(console): add IPC helpers, project queries and form rules`.

---

### Task 5: Projects pages, New Project dialog, sidebar and breadcrumbs

**Files:**

- Create:
  - `apps/native/console/src/routes/projects/route.tsx`: the layout for
    `/projects/*`. Its loader returns `{ crumb: "Projects" }` and it renders
    `<Outlet/>`.
  - `apps/native/console/src/routes/projects/index.tsx`: the list page.
  - `apps/native/console/src/routes/projects/$projectId/route.tsx`: the layout for one
    project. Its loader returns the project name as the crumb, and it owns the
    not-found handling.
  - `apps/native/console/src/routes/projects/$projectId/index.tsx`: the detail
    page.
  - in `apps/native/console/src/features/projects/`: `projects-table.tsx`,
    `new-project-dialog.tsx`, `project-form.tsx`,
    `delete-project-button.tsx`, `crumb.ts`, and `crumb.test.ts`.
- Modify:
  - `src/components/app-sidebar.tsx`: the nav shows **Dashboard** and
    **Projects** only; Settings/Help/Search are removed until they exist. Quick
    Create opens the New Project dialog. The documents section becomes
    "Recent projects".
  - `src/components/nav-main.tsx`: items become router `Link`s; the button
    reads "New Project" and the Inbox button is removed.
  - `src/components/nav-documents.tsx`: rename it to `nav-recent-projects.tsx`.
    It uses `recentProjectsQuery`, has no dropdown, and shows
    `Empty`-style text when there are no projects.
  - `src/components/site-header.tsx`: render a `Breadcrumb` built from route
    crumbs.
  - `src/routes/__root.tsx` and `src/routes/index.tsx`: the dashboard crumb.

**Interfaces:**

- Consumes: Task 4 queries, mutations, schemas and `isNotFound`.
- Produces:
  - `getCrumb(loaderData: unknown): string | undefined` in `crumb.ts`.
  - Routes that contribute a crumb return `{ crumb: string }` from their
    `loader`:
    - `/` (index) → `"Dashboard"`;
    - `projects/route.tsx` → `"Projects"`;
    - `projects/$projectId/route.tsx` → the project name, loaded with
      `queryClient.ensureQueryData(projectQuery(id))`.
  - `SiteHeader` maps `useMatches()` to the matches that have a crumb. Every
    crumb except the last links to its match `pathname`.
    - Example: on a project page, "Projects › Festival 2026".
    - Example: on the new-wristband page, "Projects › Festival 2026 › New
      wristband".
  - When the `projects/$projectId/route.tsx` loader catches an error where
    `isNotFound(e)` is true, it throws `notFound()`. That route's
    `notFoundComponent` shows "Project not found" and a "Back to projects"
    link.
  - `<NewProjectDialog open onOpenChange />`:
    - fields Name (required) and Description (textarea);
    - the submit button reads "Create" and is **disabled while the mutation is
      pending**;
    - on success it navigates to `/projects/$id`, and on error it shows
      `fieldError(e, "name")` under Name.
  - `/projects`:
    - a `ProjectsTable` (TanStack Table v9) with the columns Name (a link),
      Description (truncated), Wristbands (count), and Updated (`toLocaleDateString("en-GB")`);
    - a "New Project" button; empty state "No projects yet".
  - `/projects/$projectId`:
    - a header with the name and description and an "Edit" toggle that shows
      `ProjectForm` with Save/Cancel;
    - `DeleteProjectButton`, an `AlertDialog` that reads "Delete “{name}” and
      its {n} wristbands? This cannot be undone." On success it navigates to
      `/projects`.
    - the wristbands section lands in Task 6.

- [ ] **Step 1: Write the failing test** (`crumb.test.ts`)

```ts
it("reads crumbs from loader data", () => {
  expect(getCrumb({ crumb: "Projects" })).toBe("Projects")
  expect(getCrumb(undefined)).toBeUndefined()
  expect(getCrumb({ crumb: 3 })).toBeUndefined()
})
```

- [ ] **Step 2: Run it and confirm it fails**

  Run: `pnpm --filter console test`
  Expected: failure because `crumb.ts` is missing.

- [ ] **Step 3: Implement the routes, components and sidebar changes listed in
      Interfaces**

  Then run `pnpm --filter console generate-routes`.

- [ ] **Step 4: Verify**

  Run: `pnpm --filter console test && pnpm typecheck && pnpm lint && pnpm --filter console build`
  Expected: everything passes.

  Then the manual check, with `pnpm tauri dev` and the M0 CDP/screenshot
  technique:
  1. Create "Festival 2026" via Quick Create. The page opens and the crumb
     reads exactly "Projects › Festival 2026".
  2. It appears under Recent projects.
  3. Edit its description and confirm it is saved.
  4. Delete it and confirm you are back on `/projects`.
  5. Open `/projects/<deleted id>` directly and confirm it shows "Project not
     found".

- [ ] **Step 5: Commit**

  Commit as `feat(console): add projects pages, new project dialog and breadcrumbs`.

---

### Task 6: Wristband forms and the wristbands table

**Files:**

- Create:
  - `apps/native/console/src/routes/projects/$projectId/wristbands/new.tsx`;
  - `apps/native/console/src/routes/projects/$projectId/wristbands/$wristbandId.tsx`;
  - in `apps/native/console/src/features/projects/`: `wristband-form.tsx`,
    `category-field.tsx`, `suggest-categories.ts`,
    `suggest-categories.test.ts`, `wristbands-table.tsx`, and
    `wristband-quick-view.tsx`.
- Modify: `apps/native/console/src/routes/projects/$projectId/index.tsx` (add the
  wristbands section)
- Note: wizard step routes (`…/$wristbandId/{artwork,data,merge,export}`)
  arrive with their milestones. In M1, `$wristbandId` is the settings page.

**Interfaces:**

- Consumes: Task 4 (`wristbandFormSchema`, `toWristbandInput`,
  `WRISTBAND_DEFAULTS`, `parseQuantity`, `formatQuantity`, `filterByStatus`,
  `countByStatus`, `STATUS_LABELS`, queries and mutations, `fieldError`) and
  Task 5 (`getCrumb` convention, not-found pattern).
- Produces:
  - `suggestCategories(all: string[], typed: string, limit = 8): string[]`.
    It returns a case-insensitive prefix match on the trimmed input, keeping
    the order of `all`. It excludes an exact (case-insensitive) match of what
    is already typed, and returns `all.slice(0, limit)` when the input is
    empty.
  - `<WristbandForm defaultValues onSubmit submitLabel pending serverError />`.
    It uses TanStack Form with `wristbandFormSchema`, and its fields are:
    - **Name**.
    - **Category:** a `CategoryField` text input. Below it, up to 8 suggestion
      chips from `categoriesQuery`, filtered by a case-insensitive prefix of
      the typed text, via `suggestCategories`. Clicking a chip fills the
      field. These chips replace the spec's combobox popup on purpose, as
      plain free-text input with visible suggestions.
    - **Quantity:** a text input with `inputMode="numeric"`. A live helper
      shows `= 10,000 wristbands` once it parses, or the parse error.
    - **Security cut:** a `ToggleGroup` with "Left"/"Right".
    - **Add-ons:** two `Switch`es, "QR code" and "Sequential number".
  - The submit button is disabled while `pending`. Server errors are shown
    with `fieldError` (Validation/Conflict) per field, or as a form-level
    `FieldError` otherwise.
  - `new.tsx`:
    - crumb "New wristband";
    - submits with `useAddWristband` and, on success, navigates to
      `/projects/$projectId` with the toast `Wristband “{name}” added`.
  - `$wristbandId.tsx`:
    - crumb = the wristband name; its loader uses `wristbandQuery`, and a
      not-found error shows "Wristband not found" with a link back;
    - edits with `useUpdateWristband` (toast "Saved");
    - has a delete `AlertDialog`.
  - `<WristbandsTable rows showProject />`, built on TanStack Table v9.
    - **Tabs:** All / In progress / Ready to export / Exported, each with a
      count badge, using `filterByStatus` and `countByStatus`.
    - **Columns:** Wristband (name; it opens `WristbandQuickView`), Project
      (only when `showProject`), Category (Badge), Qty
      (`formatQuantity`, right-aligned, `tabular-nums`), Security cut, Add-ons
      ("QR", "No." badges), Status (`STATUS_LABELS`), and Updated.
    - **Empty state:** "No wristbands yet".
  - `<WristbandQuickView row />`:
    - a `Drawer` (direction `right`) listing every field read-only;
    - an "Open" button linking to
      `/projects/$projectId/wristbands/$wristbandId`.
  - The project page lists `WristbandsTable rows={wristbandsQuery(projectId)} showProject={false}`
    with an "Add wristband" button.

- [ ] **Step 1: Write the failing test** (`suggest-categories.test.ts`)

```ts
const all = ["VVIP", "VIP", "Crew", "Festival", "vendor"]
it("matches prefixes case-insensitively in order", () =>
  expect(suggestCategories(all, "v")).toEqual(["VVIP", "VIP", "vendor"]))
it("hides an exact match", () =>
  expect(suggestCategories(all, " vip ")).toEqual([]))
it("shows the first ones when empty", () =>
  expect(suggestCategories(all, "", 2)).toEqual(["VVIP", "VIP"]))
```

- [ ] **Step 2: Run it and confirm it fails**

  Run: `pnpm --filter console test`
  Expected: failure because `suggestCategories` is missing.

- [ ] **Step 3: Implement the routes and components listed in Interfaces**

- [ ] **Step 4: Verify**

  Run: `pnpm --filter console test && pnpm typecheck && pnpm lint && pnpm --filter console build`
  Expected: everything passes.

  Manual check with CDP:
  1. Add "VIP Day 1" · VVIP · `10.000` · Left · QR + No. The table shows
     `10,000` and the status "In progress".
  2. Add a second wristband named "vip day 1". Expect the inline error under
     Name: "A wristband named “vip day 1” already exists in this project".
  3. A category chip "VVIP" is suggested in the next form.
  4. The quick view drawer opens and "Open" navigates to the edit page.
  5. Change Security cut to Right, then Save; the value persists after a
     reload.
  6. Delete the wristband; it disappears from the table.

- [ ] **Step 5: Commit**

  Commit as `feat(console): add wristband forms and wristbands table`.

---

### Task 7: Dashboard on live data and block cleanup

**Files:**

- Create: in `apps/native/console/src/features/dashboard/`: `section-cards.tsx` and
  `export-activity-chart.tsx`
- Modify:
  - `apps/native/console/src/routes/index.tsx`;
  - `apps/native/console/eslint.config.js`: the block-file relaxation list now
    covers only the block files that remain;
  - `docs/DESIGN.md` §15.1a: note that the block's sample components were
    replaced by `features/dashboard`.
- Delete in `apps/native/console/src/components/`: `data-table.tsx`,
  `chart-area-interactive.tsx`, and `section-cards.tsx`. Also delete
  `apps/native/console/src/features/dashboard/sample-data.json`.

**Interfaces:**

- Consumes: `dashboardQuery` (Task 4), `DashboardOverview` (Task 3),
  `WristbandsTable` (Task 6), and `wristbandsQuery()` for all projects.
- Produces:
  - `<SectionCards overview />`: four cards, keeping the block's card styling
    and dropping its trend badges.

    | Card                   | Value                      | Footer                                    |
    | ---------------------- | -------------------------- | ----------------------------------------- |
    | Active projects        | `activeProjects`           | "Projects with wristbands still to print" |
    | Wristbands in progress | `wristbandsInProgress`     | "Not yet exported"                        |
    | Codes issued           | `codesIssued`              | "Unique QR codes generated"               |
    | Sheets exported        | `sheetsExportedLast30Days` | "Last 30 days"                            |

  - `<ExportActivityChart data />`:
    - the block's area chart restyled for `sheets` and `wristbands` per day,
      keeping the 7/30/90-day toggle;
    - when `data` is empty it shows the `Empty` component with "No exports
      yet" and "Exported sheets will appear here."
  - `/`: `SectionCards`, `ExportActivityChart`, and
    `WristbandsTable rows={all wristbands} showProject`. While loading it
    shows `Skeleton`s.

- [ ] **Step 1: Write the failing test**

  Create `src/features/dashboard/series.test.ts` for a pure helper,
  `fillDays(data: DailyExports[], days: 7 | 30 | 90, today: string): DailyExports[]`.
  It returns exactly `days` entries ending at `today`, filling missing dates
  with zeros:
  - `fillDays([{ date: "2026-11-20", sheets: 3, wristbands: 90 }], 7, "2026-11-23")`
    has length 7;
  - its entry for `"2026-11-20"` has `sheets: 3`;
  - its first date is `"2026-11-17"`.

- [ ] **Step 2: Run it and confirm it fails**

  Run: `pnpm --filter console test`
  Expected: failure because `fillDays` is missing.

- [ ] **Step 3: Implement `fillDays` in `series.ts`, the components, and the
      dashboard route, then delete the block sample files**

- [ ] **Step 4: Verify**

  Run: `pnpm --filter console test && pnpm typecheck && pnpm lint && pnpm --filter console build && grep -rn "sample-data\|data-table\|chart-area-interactive" apps/native/console/src`
  Expected: all checks pass and grep prints nothing.

  Manual check with CDP:
  - with one project and two wristbands, the cards show `1`, `2`, `0`, `0`;
  - the chart shows "No exports yet";
  - the table lists both wristbands with their project name.

  Take a screenshot.

- [ ] **Step 5: Commit**

  Commit as `feat(console): show live projects data on the dashboard`.

---

### Task 8: Docs and the M1 gate

**Files:**

- Modify:
  - `README.md`: add the `pnpm test` script row, and add the PowerShell form
    of the bindings command: `$env:UPDATE_BINDINGS=1; cargo test -p kemxtri-console bindings_are_up_to_date`.
  - `apps/native/console/src-tauri/src/ipc.rs`: the stale-bindings message also shows
    the PowerShell form.
  - `C:\Users\akbarerde\.claude\projects\d--Projects-kemxtri\memory\kemxtri-project-status.md`:
    record that M1 is done (this is not in the repo).

- [ ] **Step 1: Update the docs and the message**

  `cargo test -p kemxtri-console` still passes after the message change.

- [ ] **Step 2: Run the full gate**

  Run: `pnpm format && pnpm typecheck && pnpm lint && pnpm test && pnpm build && pnpm rust:lint && pnpm rust:test`
  Expected:
  - every command passes;
  - a second `pnpm format` changes nothing;
  - the Rust tests now include kemxtri-projects (16) and console (12).

- [ ] **Step 3: Run the persistence check manually**

  1. `pnpm tauri dev`: create a project with a wristband, then close the app.
  2. Relaunch it.
  3. Expected: the project, the wristband and the dashboard counts are
     unchanged.

- [ ] **Step 4: Commit**

  Commit as `docs: document M1 workflow and test commands`.
