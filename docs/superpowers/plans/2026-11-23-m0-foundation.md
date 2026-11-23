# M0 Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Note (2026-11-23, after M0):** the apps were later moved and renamed: `apps/desktop` → `apps/native/console` (package `console`, crate `kemxtri-console`, product "Kemxtri Console") and `apps/web` → `apps/web/main` (package `main`). Paths below are as executed.

> **Note (2026-11-23):** all tests and test tooling described below were later removed at the user's request (the monorepo keeps no test files); verification now uses throwaway scripts outside the repo.

**Goal:** Turn the TanStack Start web starter into a Tauri 2 Windows desktop app.
At the end, the shadcn `dashboard-01` shell runs inside a native window, backed
by a Rust workspace (`kernel`, architecture tests, composition root with SQLite
and migrations), and one typed IPC call round-trips.

**Architecture:**
- `apps/web` becomes `apps/desktop`: a TanStack Router SPA built by Vite, with
  `src-tauri/` as the composition-root crate.
- The Rust code is a Cargo workspace at the repo root:
  - `crates/kernel` holds pure shared types;
  - `crates/architecture-tests` enforces the clean-architecture rules;
  - `apps/desktop/src-tauri` opens SQLite, runs per-module migrations, and
    exposes commands through tauri-specta generated TypeScript bindings.

**Tech Stack:**
- Frontend: Tauri 2.12, React 19, TanStack Router + Query, Vite 8,
  Tailwind 4, shadcn/ui (base-nova).
- Rust: rusqlite 0.43 (bundled), tauri-specta 2.0.0-rc.29, Rust 1.100
  (edition 2024).

**Spec:** `docs/superpowers/specs/2026-11-23-wristband-vdp-design.md` (see
"Architecture", "App shell: shadcn block `dashboard-01`", and milestone M0).

## Global Constraints

- **Versions and target:**
  - Tauri **2** only: `tauri = "2"`, `tauri-build = "2"`,
    `@tauri-apps/cli ^2.12.6`, `@tauri-apps/api ^2.12.5`. Never the 3.x alphas.
  - Exact pins: `specta = "=2.0.0-rc.28"`, `tauri-specta = "=2.0.0-rc.29"`
    (feature `typescript`), `specta-typescript = "=0.0.15"`.
  - Windows only. The WebView2 build target is `chrome105`.
- **Paths:**
  - Data folder: `%APPDATA%\Kemxtri`, from Tauri's `app.path().data_dir()`
    joined with `"Kemxtri"`.
  - Database: `kemxtri.db` in WAL mode, with `foreign_keys = ON` and
    `busy_timeout = 5000`.
  - Vite dev server: port **3000** with `strictPort: true`. Tauri's `devUrl` is
    `http://localhost:3000`.
- **Purity rules:**
  - `crates/kernel` and every `crates/modules/*/src/domain/**` must not
    reference `serde`, `specta`, `rusqlite`, `tauri`, `krilla`, `hayro`,
    `std::fs`, `std::net`, `std::process`, or `infrastructure::`.
  - Module crates must not depend on each other.
- **shadcn:**
  - Primitives live in `packages/ui` and stay identical to the registry, so
    never run `add` with `--overwrite`.
  - Blocks are added from the app path: run `npx shadcn@latest add dashboard-01`
    inside `apps/desktop`.
- **Writing and commits:**
  - UI copy and repo docs are in English.
  - Prettier style: no semicolons, double quotes, `es5` trailing commas,
    80 columns.
  - Conventional Commits, and every commit message ends with
    `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Generated files are never hand-edited:** `src/routeTree.gen.ts` and
  `src/lib/ipc/bindings.ts`.

## Review Focus

1. **First launch on a fresh PC.** The `%APPDATA%\Kemxtri` folder does not
   exist, and the user profile path may contain spaces. The app must create the
   folder and the database. *Test:* Task 4,
   `open_database_creates_missing_dirs_and_sets_pragmas`.
2. **Restarting the app.** Migrations must not re-run or fail on an existing
   database. *Test:* Task 4, `migrate_applies_pending_steps_once`.
3. **A broken migration.** Nothing from the failed step may persist, and it is
   not recorded as applied. *Test:* Task 4,
   `failed_step_rolls_back_and_is_not_recorded`.
4. **A second app instance, or a second connection, on the same database file.**
   It must open and read instead of failing with "database is locked". *Test:*
   Task 4, `second_connection_can_read_while_first_is_open`.
5. **A Rust command changes but `bindings.ts` is stale.** The frontend would
   typecheck against a lie. *Test:* Task 5, `bindings_are_up_to_date`.

---

### Task 1: Cargo workspace and `kernel` crate

**Files:**
- Create: `Cargo.toml` (workspace root), `crates/kernel/Cargo.toml`,
  `crates/kernel/src/{lib.rs,units.rs,geometry.rs,color.rs,ids.rs,clock.rs,error.rs}`
- Modify: `.gitignore` (add `/target/`), `.prettierignore` (add `target/`)

**Interfaces:**
- Produces (package `kemxtri-kernel`, imported as `kemxtri_kernel`):
  - `units`:
    - `pub struct Mm(pub f64)` and `pub struct Pt(pub f64)`, both
      `Copy, Debug, PartialEq, PartialOrd, Default`.
    - `pub const PT_PER_MM: f64 = 72.0 / 25.4`.
    - `Mm::to_pt(self) -> Pt`, `Pt::to_mm(self) -> Mm`,
      `Mm::approx_eq(self, other: Mm, tol: Mm) -> bool`.
    - `Add`, `Sub`, `Neg`, and `Mul<f64>` for `Mm`.
  - `geometry`:
    - `pub struct Point { pub x: Mm, pub y: Mm }`.
    - `pub struct Size { pub width: Mm, pub height: Mm }`.
    - `pub struct Rect { pub origin: Point, pub size: Size }` with
      `Rect::new(x: f64, y: f64, width: f64, height: f64) -> Rect`,
      `right(&self) -> Mm`, `bottom(&self) -> Mm`, and
      `contains_rect(&self, other: &Rect, tol: Mm) -> bool`.
  - `color::Cmyk`:
    - Private `f32` fields.
    - `Cmyk::new(c: f32, m: f32, y: f32, k: f32) -> Result<Cmyk, KernelError>`.
    - `pub const WHITE: Cmyk` (0, 0, 0, 0) and `pub const K100: Cmyk`
      (0, 0, 0, 1).
    - `components(&self) -> [f32; 4]`.
  - `ids`:
    - The macro `define_id!(Name)` generates `pub struct Name(uuid::Uuid)` with
      `Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash`.
    - It also provides `Name::new()` (UUID v7), `as_uuid(&self) -> &uuid::Uuid`,
      `Display` (lowercase hyphenated), and `FromStr` with
      `Err = KernelError`.
  - `clock`:
    - `pub trait Clock: Send + Sync { fn now_unix_ms(&self) -> i64; }`
    - `pub struct SystemClock;` and `pub struct FixedClock(pub i64);`
  - `error`: `pub enum KernelError { ColorOutOfRange { channel: char, value: f32 }, InvalidId(String) }`
    (`thiserror`, `PartialEq`).
- The kernel depends only on `uuid` (feature `v7`) and `thiserror`. It has
  **no serde**. `Transform` (listed in the spec) is added in M2, when
  the engine first needs it.

- [ ] **Step 1: Create the workspace root `Cargo.toml`**

  - `[workspace]` with `resolver = "3"` and
    `members = ["crates/kernel"]`. Later tasks append to `members`; list each
    member explicitly, with no globs.
  - `[workspace.package]`: `version = "0.0.1"`, `edition = "2024"`,
    `publish = false`.
  - `[workspace.lints.rust]`: `unsafe_code = "forbid"`.
  - `[workspace.lints.clippy]`: `all = { level = "warn", priority = -1 }`.
  - `[workspace.dependencies]`: `thiserror = "2"`,
    `uuid = { version = "1", features = ["v7"] }`,
    `serde = { version = "1", features = ["derive"] }`, `serde_json = "1"`,
    `rusqlite = { version = "0.43", features = ["bundled"] }`,
    `tempfile = "3"`, `tauri = "2"`, `tauri-build = "2"`,
    `specta = { version = "=2.0.0-rc.28", features = ["derive"] }`,
    `tauri-specta = { version = "=2.0.0-rc.29", features = ["typescript"] }`,
    `specta-typescript = "=0.0.15"`.
  - `crates/kernel/Cargo.toml` inherits `version`, `edition`, `publish`, and
    `[lints] workspace = true`.

- [ ] **Step 2: Write the failing tests** (in `#[cfg(test)] mod tests` of each file)

```rust
// units.rs — values are the reference sheet/artwork MediaBoxes in pt
#[test] fn mm_to_pt_matches_reference_boxes() {
    for (mm, pt) in [(455.0, 1289.7638), (315.0, 892.9134), (225.0, 637.7953), (20.0, 56.6929)] {
        assert!((Mm(mm).to_pt().0 - pt).abs() < 1e-4, "{mm} mm");
    }
}
#[test] fn pt_round_trip_is_lossless() {
    assert!((Mm(7.565).to_pt().to_mm().0 - 7.565).abs() < 1e-12);
}
#[test] fn mm_arithmetic() {
    assert!((Mm(7.565) + Mm(20.0) * 14.0).approx_eq(Mm(287.565), Mm(1e-9)));
}
// geometry.rs
#[test] fn rect_edges() {
    let slot = Rect::new(2.5, 7.565, 225.0, 20.0);
    assert!(slot.right().approx_eq(Mm(227.5), Mm(1e-9)));
    assert!(slot.bottom().approx_eq(Mm(27.565), Mm(1e-9)));
}
#[test] fn contains_rect_with_tolerance() {
    let sheet = Rect::new(0.0, 0.0, 455.0, 315.0);
    assert!(sheet.contains_rect(&Rect::new(227.5, 287.565, 225.0, 20.0), Mm(0.0)));
    assert!(!sheet.contains_rect(&Rect::new(231.0, 0.0, 225.0, 20.0), Mm(0.001)));
}
// color.rs
#[test] fn cmyk_accepts_unit_range_and_rejects_outside() {
    assert_eq!(Cmyk::new(0.2, 0.0, 0.0, 0.6).unwrap().components(), [0.2, 0.0, 0.0, 0.6]);
    assert_eq!(Cmyk::new(1.2, 0.0, 0.0, 0.0), Err(KernelError::ColorOutOfRange { channel: 'c', value: 1.2 }));
    assert!(Cmyk::new(0.0, 0.0, f32::NAN, 0.0).is_err());
    assert_eq!(Cmyk::WHITE.components(), [0.0, 0.0, 0.0, 0.0]);
    assert_eq!(Cmyk::K100.components(), [0.0, 0.0, 0.0, 1.0]);
}
// ids.rs
crate::define_id!(TestId);
#[test] fn new_ids_are_v7_and_time_ordered() {
    let a = TestId::new(); let b = TestId::new();
    assert_eq!(a.as_uuid().get_version_num(), 7);
    assert!(a < b);
}
#[test] fn id_round_trips_through_string() {
    let id = TestId::new();
    assert_eq!(id.to_string().parse::<TestId>().unwrap(), id);
    assert!(matches!("not-a-uuid".parse::<TestId>(), Err(KernelError::InvalidId(_))));
}
// clock.rs
#[test] fn clocks() {
    assert_eq!(FixedClock(1_700_000_000_000).now_unix_ms(), 1_700_000_000_000);
    assert!(SystemClock.now_unix_ms() > 1_700_000_000_000);
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-kernel`
  Expected: compile errors because the types are not defined yet.

- [ ] **Step 4: Implement the modules listed in Interfaces**

  - `lib.rs` declares `pub mod` for each file.
  - `define_id!` is `#[macro_export]` and refers to `$crate::error::KernelError`
    and `::uuid`, so module crates must also depend on `uuid`.
  - `Cmyk::new` rejects any channel that is NaN or outside `0.0..=1.0`,
    reporting the first bad channel in the order c, m, y, k.

- [ ] **Step 5: Run the checks and confirm they pass**

  Run: `cargo test -p kemxtri-kernel && cargo clippy -p kemxtri-kernel --all-targets -- -D warnings && cargo fmt --all --check`
  Expected: all tests pass, with no warnings and no formatting diff.

- [ ] **Step 6: Commit**

  `git add Cargo.toml Cargo.lock crates/kernel .gitignore .prettierignore`, then commit as
  `feat(kernel): add Rust workspace and shared kernel types`.

---

### Task 2: Architecture tests crate

**Files:**
- Create: `crates/architecture-tests/Cargo.toml`,
  `crates/architecture-tests/src/lib.rs`,
  `crates/architecture-tests/tests/workspace_rules.rs`
- Modify: `Cargo.toml` (add the member `crates/architecture-tests`)

**Interfaces:**
- Consumes: the crate path `crates/kernel/src` (Task 1).
- Produces (package `kemxtri-architecture-tests`, used only by its own tests):
  - `pub const FORBIDDEN_IN_PURE_CODE: &[&str] = &["serde", "specta", "rusqlite", "tauri", "krilla", "hayro", "std::fs", "std::net", "std::process", "infrastructure"];`
  - `pub struct Violation { pub file: PathBuf, pub line: usize, pub pattern: &'static str }`
    (`Debug, PartialEq`)
  - `pub fn forbidden_imports(file: &Path, source: &str) -> Vec<Violation>`
  - `pub fn pure_source_files(workspace_root: &Path) -> Vec<PathBuf>`: every
    `.rs` under `crates/kernel/src` and `crates/modules/*/src/domain`.
  - `pub fn cross_module_dependencies(metadata: &serde_json::Value) -> Vec<(String, String)>`:
    pairs of (module package, module package it depends on).
- Dependencies: `serde_json` only. The workspace walk uses `std::fs`, which is
  fine because this crate is not pure code.

- [ ] **Step 1: Write the failing unit tests** (in `src/lib.rs`)

```rust
#[test] fn flags_forbidden_use_statements() {
    let v = forbidden_imports(Path::new("a.rs"), "use serde::Serialize;\nuse std::fs::read;\nuse crate::units::Mm;\n");
    assert_eq!(v.iter().map(|v| (v.line, v.pattern)).collect::<Vec<_>>(), vec![(1, "serde"), (2, "std::fs")]);
}
#[test] fn flags_fully_qualified_paths() {
    let v = forbidden_imports(Path::new("a.rs"), "fn f(p: &str) { let _ = rusqlite::Connection::open(p); }\n");
    assert_eq!(v.len(), 1); assert_eq!(v[0].pattern, "rusqlite");
}
#[test] fn ignores_comments_and_lookalike_names() {
    let src = "// serde:: is mentioned in a comment\nlet tauriness = 1;\nuse crate::infrastructure_free::X;\n";
    assert!(forbidden_imports(Path::new("a.rs"), src).is_empty());
}
#[test] fn flags_module_to_module_dependencies() {
    let meta = serde_json::json!({ "packages": [
        { "name": "kemxtri-projects", "manifest_path": "D:\\r\\crates\\modules\\projects\\Cargo.toml",
          "dependencies": [ { "name": "kemxtri-kernel" }, { "name": "kemxtri-dataset" } ] },
        { "name": "kemxtri-dataset", "manifest_path": "D:/r/crates/modules/dataset/Cargo.toml",
          "dependencies": [ { "name": "kemxtri-kernel" } ] },
        { "name": "kemxtri-kernel", "manifest_path": "D:/r/crates/kernel/Cargo.toml", "dependencies": [] } ] });
    assert_eq!(cross_module_dependencies(&meta), vec![("kemxtri-projects".to_string(), "kemxtri-dataset".to_string())]);
}
```

- [ ] **Step 2: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-architecture-tests --lib`
  Expected: compile errors because the functions are not defined yet.

- [ ] **Step 3: Implement the functions**

  - **Comment stripping:** drop everything from `//` to the end of the line.
  - **Matching:** a pattern matches when it appears as a whole path segment
    followed by `::`. "Whole segment" means the preceding character is the start
    of the line or one of ` (<&{:,!`, and the character after the pattern is
    `:`. A `use <pattern>` line counts as well.
  - **Path normalization:** convert `\` to `/` before testing whether
    `manifest_path` contains `/crates/modules/`.

- [ ] **Step 4: Write the workspace integration tests** (`tests/workspace_rules.rs`)

```rust
fn root() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../..") }
#[test] fn pure_code_has_no_forbidden_imports() {
    let files = pure_source_files(&root());
    assert!(!files.is_empty(), "kernel sources must be found");
    let violations: Vec<_> = files.iter()
        .flat_map(|f| forbidden_imports(f, &std::fs::read_to_string(f).unwrap())).collect();
    assert!(violations.is_empty(), "{violations:#?}");
}
#[test] fn modules_do_not_depend_on_each_other() {
    let out = std::process::Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"]).current_dir(root()).output().unwrap();
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(cross_module_dependencies(&meta).is_empty());
}
```

- [ ] **Step 5: Run the tests and confirm they pass**

  Run: `cargo test -p kemxtri-architecture-tests && cargo clippy --workspace --all-targets -- -D warnings`
  Expected: 6 tests pass and there are no warnings.

- [ ] **Step 6: Commit**

  Commit as `test(arch): enforce pure kernel/domain code and module isolation`.

---

### Task 3: Convert `apps/web` (Start) into `apps/desktop` (Router SPA)

**Files:**
- Move: `git mv apps/web apps/desktop`
- Create: `apps/desktop/index.html`, `apps/desktop/src/main.tsx`
- Modify:
  - `apps/desktop/package.json`, `apps/desktop/vite.config.ts`,
    `apps/desktop/src/router.tsx`, `apps/desktop/src/routes/__root.tsx`;
  - `apps/desktop/tsconfig.json`: add
    `"exclude": ["node_modules", "dist", "src-tauri"]`;
  - `apps/desktop/eslint.config.js`: add `src/routeTree.gen.ts` and
    `src/lib/ipc/bindings.ts` to `ignores`;
  - `.prettierignore`: add `apps/desktop/src/routeTree.gen.ts`,
    `apps/desktop/src/lib/ipc/bindings.ts`, and `apps/desktop/src-tauri/gen/`.
- Delete: `apps/desktop/public/manifest.json`, `apps/desktop/public/robots.txt`

**Interfaces:**
- Produces:
  - `createAppRouter(queryClient: QueryClient)` in `src/router.tsx`, with
    router context type `{ queryClient: QueryClient }`.
  - The root route is created with
    `createRootRouteWithContext<{ queryClient: QueryClient }>()`.
  - Each page renders inside the root route's `<Outlet />`.

- [ ] **Step 1: Rename the app and update its package**

  - **Package:** set `name` to `"desktop"`.
  - **Scripts:** `"dev": "vite --port 3000 --strictPort"`,
    `"build": "vite build"`, and `"preview": "vite preview --port 3000"`. Keep
    `lint`, `format`, `typecheck`, and `generate-routes`.
  - **Remove:** `@tanstack/react-start`, `@tanstack/react-devtools`,
    `@tanstack/react-router-devtools`, `@tanstack/devtools-vite`.
  - **Add:** `@tanstack/react-query` (latest) and `@tanstack/router-plugin`
    `^1.169.0` as a dev dependency.
  - Run `pnpm install`.

- [ ] **Step 2: Create the SPA entry point**

  - `index.html` contains `<html lang="en">`, `<title>Kemxtri</title>`,
    `<div id="root"></div>`, and
    `<script type="module" src="/src/main.tsx"></script>`.
  - `src/main.tsx`:
    - imports `@workspace/ui/globals.css`;
    - creates one `QueryClient`;
    - renders `<QueryClientProvider><RouterProvider router={createAppRouter(queryClient)} /></QueryClientProvider>`
      into `#root`, inside `StrictMode`.

- [ ] **Step 3: Rewrite `vite.config.ts`**

  - **Plugins, in order:**
    `tanstackRouter({ target: "react", autoCodeSplitting: true })` (from
    `@tanstack/router-plugin/vite`), `viteReact()`, `tailwindcss()`.
  - **`resolve`:** `{ tsconfigPaths: true }`.
  - **Tauri settings:**
    - `clearScreen: false` and
      `server: { port: 3000, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } }`;
    - `envPrefix: ["VITE_", "TAURI_ENV_"]`;
    - `build: { target: "chrome105", minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false, sourcemap: !!process.env.TAURI_ENV_DEBUG }`.

- [ ] **Step 4: Replace the Start root**

  - `__root.tsx` exports a `Route` created with
    `createRootRouteWithContext`. It has `component: RootLayout` (which renders
    `<Outlet />` for now) and keeps the existing `notFoundComponent`.
  - Delete `HeadContent`, `Scripts`, and `shellComponent`.
  - `routes/index.tsx` keeps the starter content for now.
  - `router.tsx` exports `createAppRouter` with the current options plus
    `context: { queryClient }`.

- [ ] **Step 5: Verify**

  Run: `pnpm --filter desktop generate-routes && pnpm typecheck && pnpm lint && pnpm --filter desktop build`
  Expected:
  - every command succeeds;
  - `apps/desktop/dist/index.html` exists;
  - `grep -r "react-start" apps/desktop/src` prints nothing.

  Then run `pnpm --filter desktop dev`, open `http://localhost:3000`, and
  confirm the starter page renders. Stop the server.

- [ ] **Step 6: Commit**

  Commit as `refactor(desktop): convert TanStack Start app into a Router SPA`.

---

### Task 4: Tauri composition root with SQLite and migrations

**Files:**
- Create in `apps/desktop/src-tauri/`:
  - `Cargo.toml`, `build.rs`, `tauri.conf.json`,
    `capabilities/default.json`;
  - `icons/icon.ico` (a copy of `apps/desktop/public/favicon.ico`);
  - `src/main.rs`, `src/lib.rs`, `src/state.rs`, `src/db.rs`.
- Modify:
  - `Cargo.toml`: add the member `apps/desktop/src-tauri`;
  - `apps/desktop/package.json`: add the script `"tauri": "tauri"`, the dev
    dependency `@tauri-apps/cli ^2.12.6`, and the dependency
    `@tauri-apps/api ^2.12.5`;
  - root `package.json`: add the scripts
    - `"tauri": "pnpm --filter desktop tauri"`,
    - `"rust:test": "cargo test --workspace"`,
    - `"rust:lint": "cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --all --check"`;
  - `.gitignore`: add `apps/desktop/src-tauri/gen/schemas`.

**Interfaces:**
- Consumes: `kemxtri_kernel::clock::{Clock, SystemClock, FixedClock}` (Task 1).
- Produces (package `kemxtri-desktop`, lib `kemxtri_desktop_lib`):
  - `db::ModuleMigrations { pub module: &'static str, pub steps: &'static [(u32, &'static str)] }`
    (`Clone, Copy`).
  - `db::AppliedMigration { pub module: String, pub version: u32 }`
    (`Debug, PartialEq`).
  - `db::DbError`, implemented with `thiserror`:
    `Io(std::io::Error)`, `Sqlite(rusqlite::Error)`, and
    `InvalidMigrationOrder { module: String, version: u32 }`.
  - `db::open_database(path: &Path) -> Result<rusqlite::Connection, DbError>`.
  - `db::migrate(conn: &mut Connection, modules: &[ModuleMigrations], clock: &dyn Clock) -> Result<Vec<AppliedMigration>, DbError>`.
  - `db::applied_migrations(conn: &Connection) -> Result<Vec<AppliedMigration>, DbError>`:
    the highest applied version per module, ordered by module.
  - `db::SYSTEM_MIGRATIONS: ModuleMigrations`, with `module: "system"` and
    `steps: &[(1, "CREATE TABLE system_settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) STRICT;")]`.
  - `db::all_migrations() -> Vec<ModuleMigrations>`. In M0 this returns
    `vec![SYSTEM_MIGRATIONS]`, and each later module appends its own.
  - `state::AppState { pub db: std::sync::Mutex<Connection>, pub data_dir: PathBuf }`.
  - `pub fn run()` in `lib.rs`.

- [ ] **Step 1: Create the crate skeleton**

  - **`Cargo.toml`:**
    - inherits the workspace fields, with `[lints] workspace = true`;
    - `[lib] name = "kemxtri_desktop_lib"`;
    - dependencies: `kemxtri-kernel` (path), `tauri`, `tauri-specta`, `specta`,
      `specta-typescript`, `serde`, `rusqlite`, `thiserror`;
    - dev dependency: `tempfile`;
    - build dependency: `tauri-build`.
  - **`build.rs`:** calls `tauri_build::build()`.
  - **`tauri.conf.json`:**
    - `productName: "Kemxtri"`, `version: "0.0.1"`,
      `identifier: "com.kemxtri.desktop"`;
    - `build: { devUrl: "http://localhost:3000", frontendDist: "../dist", beforeDevCommand: "pnpm dev", beforeBuildCommand: "pnpm build" }`;
    - `app.windows: [{ label: "main", title: "Kemxtri", width: 1440, height: 900, minWidth: 1024, minHeight: 680 }]`;
    - `app.security.csp: "default-src 'self' ipc: http://ipc.localhost; img-src 'self' asset: http://asset.localhost blob: data:; style-src 'self' 'unsafe-inline'; font-src 'self' data:"`;
    - `bundle: { active: false, icon: ["icons/icon.ico"] }`. The installer is
      M6.
  - **`capabilities/default.json`:**
    `{ "identifier": "default", "windows": ["main"], "permissions": ["core:default"] }`.
  - **`main.rs`:** `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
    and `fn main() { kemxtri_desktop_lib::run() }`.

- [ ] **Step 2: Write the failing tests** (`src/db.rs`, `#[cfg(test)]`)

```rust
const ALPHA_OK: ModuleMigrations = ModuleMigrations { module: "alpha", steps: &[
    (1, "CREATE TABLE alpha_a (x INTEGER) STRICT;"), (2, "CREATE TABLE alpha_b (x INTEGER) STRICT;") ] };
fn table_exists(c: &Connection, name: &str) -> bool {
    c.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [name], |r| r.get::<_, i64>(0)).unwrap() == 1
}
#[test] fn open_database_creates_missing_dirs_and_sets_pragmas() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("Kemxtri Data").join("nested").join("kemxtri.db");
    let c = open_database(&path).unwrap();
    assert!(path.exists());
    assert_eq!(c.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0)).unwrap(), "wal");
    assert_eq!(c.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert_eq!(c.query_row("PRAGMA busy_timeout", [], |r| r.get::<_, i64>(0)).unwrap(), 5000);
}
#[test] fn migrate_applies_pending_steps_once() {
    let tmp = tempfile::tempdir().unwrap();
    let mut c = open_database(&tmp.path().join("k.db")).unwrap();
    let first = migrate(&mut c, &[ALPHA_OK], &FixedClock(1)).unwrap();
    assert_eq!(first, vec![AppliedMigration { module: "alpha".into(), version: 1 }, AppliedMigration { module: "alpha".into(), version: 2 }]);
    assert!(migrate(&mut c, &[ALPHA_OK], &FixedClock(2)).unwrap().is_empty());
    assert_eq!(applied_migrations(&c).unwrap(), vec![AppliedMigration { module: "alpha".into(), version: 2 }]);
}
#[test] fn failed_step_rolls_back_and_is_not_recorded() {
    const BROKEN: ModuleMigrations = ModuleMigrations { module: "alpha", steps: &[
        (1, "CREATE TABLE alpha_a (x INTEGER) STRICT;"), (2, "CREATE TABLE alpha_c (x INTEGER) STRICT; THIS IS NOT SQL;") ] };
    let tmp = tempfile::tempdir().unwrap();
    let mut c = open_database(&tmp.path().join("k.db")).unwrap();
    assert!(matches!(migrate(&mut c, &[BROKEN], &FixedClock(1)), Err(DbError::Sqlite(_))));
    assert!(table_exists(&c, "alpha_a"));
    assert!(!table_exists(&c, "alpha_c"));
    assert_eq!(applied_migrations(&c).unwrap(), vec![AppliedMigration { module: "alpha".into(), version: 1 }]);
}
#[test] fn rejects_out_of_order_versions_before_applying_anything() {
    const BAD: ModuleMigrations = ModuleMigrations { module: "alpha", steps: &[
        (2, "CREATE TABLE alpha_a (x INTEGER) STRICT;"), (1, "CREATE TABLE alpha_b (x INTEGER) STRICT;") ] };
    let tmp = tempfile::tempdir().unwrap();
    let mut c = open_database(&tmp.path().join("k.db")).unwrap();
    assert!(matches!(migrate(&mut c, &[BAD], &FixedClock(1)), Err(DbError::InvalidMigrationOrder { version: 2, .. })));
    assert!(!table_exists(&c, "alpha_a"));
}
#[test] fn second_connection_can_read_while_first_is_open() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("k.db");
    let mut first = open_database(&path).unwrap();
    migrate(&mut first, &all_migrations(), &FixedClock(1)).unwrap();
    let second = open_database(&path).unwrap();
    assert_eq!(applied_migrations(&second).unwrap(), vec![AppliedMigration { module: "system".into(), version: 1 }]);
}
```

- [ ] **Step 3: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-desktop db::`
  Expected: compile errors because the `db` functions are not defined yet.

- [ ] **Step 4: Implement `open_database`, `migrate`, and `applied_migrations`**

  - **`open_database`:**
    - creates the parent directories with `std::fs::create_dir_all`;
    - opens the database, then executes
      `PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;`;
    - sets `conn.busy_timeout(Duration::from_millis(5000))`.
  - **`migrate`:**
    1. **Validate first.** In every module, versions must start at 1 and rise
       by exactly 1. Otherwise return `InvalidMigrationOrder` with the first
       offending version.
    2. Run
       `CREATE TABLE IF NOT EXISTS schema_migrations (module TEXT NOT NULL, version INTEGER NOT NULL, applied_at_ms INTEGER NOT NULL, PRIMARY KEY (module, version)) STRICT`.
    3. For each module (in the order given), take each step whose version is
       above that module's `MAX(version)` and apply it in **its own
       transaction**: `execute_batch(sql)`, then
       `INSERT INTO schema_migrations` with `clock.now_unix_ms()`, then
       commit. Push the step onto the returned list.
  - **`applied_migrations`:**
    `SELECT module, MAX(version) FROM schema_migrations GROUP BY module ORDER BY module`.
    It returns an empty list when the table does not exist yet.

- [ ] **Step 5: Wire up `run()`**

  1. Build `tauri::Builder::default()`.
  2. In `.setup`, resolve `data_dir = app.path().data_dir()?.join("Kemxtri")`.
  3. Run `open_database(&data_dir.join("kemxtri.db"))`, then
     `migrate(..., &all_migrations(), &SystemClock)`.
  4. Call `app.manage(AppState { .. })`.
  5. Map any error with `Box<dyn Error>` so that setup fails loudly.

  IPC wiring comes in Task 5.

- [ ] **Step 6: Run the tests and confirm they pass**

  Run: `pnpm install && cargo test -p kemxtri-desktop && pnpm rust:lint`
  Expected: 5 tests pass, with no clippy warnings and no formatting diff.

  Then run `pnpm tauri dev`. Expected:
  - a native window titled "Kemxtri" shows the starter page;
  - `%APPDATA%\Kemxtri\kemxtri.db` exists;
  - closing and relaunching the app works without errors.

- [ ] **Step 7: Commit**

  Commit as `feat(desktop): add Tauri 2 shell with SQLite and per-module migrations`.

---

### Task 5: Typed IPC — `app_info` command and generated bindings

**Files:**
- Create in `apps/desktop/src-tauri/src/`: `error.rs`, `commands/mod.rs`,
  `commands/system.rs`, `ipc.rs`.
- Create in `apps/desktop/src/lib/ipc/`: `bindings.ts` (generated) and
  `queries.ts`.
- Modify: `apps/desktop/src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `AppState`, `applied_migrations`, `open_database`, `migrate`, and
  `all_migrations` (Task 4).
- Produces:
  - `error::CommandError`: `#[derive(Debug, thiserror::Error, serde::Serialize, specta::Type)]`
    with `#[serde(tag = "kind", content = "message")]` and a single variant
    `Database(String)`, implementing `From<DbError>`.
  - `commands::system::AppInfo { version: String, data_dir: String, schema: Vec<SchemaVersion> }`
    and `SchemaVersion { module: String, version: u32 }`, both with
    `#[derive(serde::Serialize, specta::Type, Debug, PartialEq)]` and
    `#[serde(rename_all = "camelCase")]`.
  - `commands::system::app_info_from(state: &AppState) -> Result<AppInfo, CommandError>`
    (testable core).
  - `#[tauri::command] #[specta::specta] pub fn app_info(state: tauri::State<'_, AppState>) -> Result<AppInfo, CommandError>`.
  - `ipc::specta_builder() -> tauri_specta::Builder<tauri::Wry>`, registering
    `collect_commands![commands::system::app_info]` with the default error
    handling (`Throw`), so TypeScript sees `commands.appInfo(): Promise<AppInfo>`.
  - `ipc::export_bindings(path: &Path)`, which uses
    `specta_typescript::Typescript::default()`.
  - `pub const ipc::BINDINGS_PATH: &str = "../src/lib/ipc/bindings.ts"`
    (relative to `CARGO_MANIFEST_DIR`).
  - In TypeScript: `appInfoQuery`, built with
    `queryOptions({ queryKey: ["app-info"], queryFn: () => commands.appInfo() })`
    in `src/lib/ipc/queries.ts`.

- [ ] **Step 1: Write the failing tests**

```rust
// commands/system.rs
#[test] fn app_info_reports_version_data_dir_and_schema() {
    let tmp = tempfile::tempdir().unwrap();
    let mut conn = open_database(&tmp.path().join("kemxtri.db")).unwrap();
    migrate(&mut conn, &all_migrations(), &FixedClock(1)).unwrap();
    let state = AppState { db: Mutex::new(conn), data_dir: tmp.path().to_path_buf() };
    let info = app_info_from(&state).unwrap();
    assert_eq!(info.version, "0.0.1");
    assert_eq!(info.data_dir, tmp.path().display().to_string());
    assert_eq!(info.schema, vec![SchemaVersion { module: "system".into(), version: 1 }]);
}
// ipc.rs
#[test] fn bindings_are_up_to_date() {
    let committed = Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS_PATH);
    if std::env::var_os("UPDATE_BINDINGS").is_some() { export_bindings(&committed).unwrap(); return; }
    let tmp = tempfile::tempdir().unwrap();
    let fresh = tmp.path().join("bindings.ts");
    export_bindings(&fresh).unwrap();
    let norm = |p: &Path| std::fs::read_to_string(p).unwrap().replace("\r\n", "\n");
    assert_eq!(norm(&committed), norm(&fresh), "bindings.ts is stale: run `UPDATE_BINDINGS=1 cargo test -p kemxtri-desktop bindings_are_up_to_date`");
}
```

- [ ] **Step 2: Run the tests and confirm they fail**

  Run: `cargo test -p kemxtri-desktop`
  Expected: compile errors because `app_info_from` and `export_bindings` are
  not defined yet.

- [ ] **Step 3: Implement**

  - **The command and the builder,** as given in Interfaces.
  - **`run()` changes:**
    - in debug builds, call
      `export_bindings(Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS_PATH))`
      before building;
    - pass `.invoke_handler(builder.invoke_handler())`;
    - call `builder.mount_events(app)` in setup.
  - **Error mapping:** lock poisoning becomes
    `CommandError::Database("database lock poisoned")`.

- [ ] **Step 4: Generate the bindings and run the tests**

  Run: `UPDATE_BINDINGS=1 cargo test -p kemxtri-desktop bindings_are_up_to_date && cargo test -p kemxtri-desktop && pnpm typecheck`
  Expected:
  - `apps/desktop/src/lib/ipc/bindings.ts` exists and exports
    `commands.appInfo`;
  - all tests pass;
  - typecheck passes.

- [ ] **Step 5: Add `queries.ts` and smoke-test it from the starter page**

  On `routes/index.tsx`, render `useQuery(appInfoQuery).data?.version`. This
  is temporary and is replaced in Task 7.

  Run `pnpm tauri dev`. Expected: the page shows `0.0.1`.

- [ ] **Step 6: Commit**

  Commit as `feat(desktop): add typed app_info IPC via tauri-specta bindings`.

---

### Task 6: UI fonts — Geist Mono and Bricolage Grotesque

**Files:**
- Modify: `packages/ui/package.json`, `packages/ui/src/styles/globals.css`,
  `docs/DESIGN.md` §4.1

**Interfaces:**
- Produces:
  - Tailwind utilities `font-heading` (Bricolage Grotesque) and `font-mono`
    (Geist Mono). `font-sans` stays Geist.

- [ ] **Step 1: Add the font packages**

  Add `@fontsource-variable/geist-mono` and
  `@fontsource-variable/bricolage-grotesque` (both `^5.3.0`) to
  `packages/ui`, then run `pnpm install`.

- [ ] **Step 2: Wire up the fonts in `globals.css`**

  - Add `@import` for both packages next to the Geist import.
  - In `@theme inline`, set
    `--font-heading: 'Bricolage Grotesque Variable', sans-serif;` and
    `--font-mono: 'Geist Mono Variable', monospace;`.

- [ ] **Step 3: Update `docs/DESIGN.md` §4.1**

  - Change the table rows for `--font-heading` and Monospace to the new values.
  - In the bullet about bundled fonts, list all three `@fontsource-variable`
    packages.

- [ ] **Step 4: Verify**

  Run: `pnpm typecheck && pnpm lint && pnpm --filter desktop build`
  Expected:
  - all commands pass;
  - `apps/desktop/dist/assets` contains `.woff2` files whose names include
    `geist-mono` and `bricolage`.

- [ ] **Step 5: Commit**

  Commit as `feat(ui): add Geist Mono and Bricolage Grotesque fonts`.

---

### Task 7: `dashboard-01` block as the app shell

**Files:**
- Create (by the CLI, in `apps/desktop/src/components/`): `app-sidebar.tsx`,
  `nav-main.tsx`, `nav-documents.tsx`, `nav-secondary.tsx`, `site-header.tsx`,
  `section-cards.tsx`, `chart-area-interactive.tsx`, `data-table.tsx`
- Create:
  - `apps/desktop/src/components/app-info-footer.tsx`;
  - `apps/desktop/src/features/dashboard/sample-data.json`, which is the
    block's `data.json` moved here.
- Modify: `apps/desktop/src/routes/__root.tsx`,
  `apps/desktop/src/routes/index.tsx`, `docs/DESIGN.md` §15
- Delete:
  - `nav-user.tsx`;
  - the block's Next.js page file (`app/dashboard/page.tsx`, wherever the CLI
    writes it);
  - any `apps/desktop/src/hooks/use-mobile.ts` the CLI creates.

**Interfaces:**
- Consumes: `appInfoQuery` (Task 5) and the router context (Task 3).
- Produces:
  - `RootLayout` in `__root.tsx`:
    `SidebarProvider` (style `--sidebar-width: calc(var(--spacing) * 72)`,
    `--header-height: calc(var(--spacing) * 12)`) → `AppSidebar variant="inset"`
    + `SidebarInset` → `SiteHeader` + `<Outlet />`.
  - `AppInfoFooter()`: a sidebar footer showing `Kemxtri v{version}` and the
    data folder (truncated, with the full path in `title`).
  - The `/` route renders the block's page body (`SectionCards`,
    `ChartAreaInteractive`, `DataTable data={sampleData}`).

- [ ] **Step 1: Run the block install**

  Run: `cd apps/desktop && npx shadcn@latest add dashboard-01 --yes`. Do not
  pass `--overwrite`, and answer **No** to any overwrite prompt.

  Then run `git status --porcelain packages/ui/src/components packages/ui/src/hooks`.
  Expected:
  - no line starting with ` M`, meaning no existing primitive changed;
  - only new `??` files, if any.

- [ ] **Step 2: Fix the imports and the page structure**

  - **Imports:**
    - Replace every `@/hooks/use-mobile` import with
      `@workspace/ui/hooks/use-mobile`.
    - `grep -rn "next/\|@/hooks/" apps/desktop/src` must print nothing.
  - **Page structure:**
    - Move the outer shell from the block page into `RootLayout`.
    - Move the inner content into `routes/index.tsx`, importing
      `sampleData from "@/features/dashboard/sample-data.json"`.
  - **Sidebar:**
    - In `AppSidebar`, set the brand text to `Kemxtri`.
    - Replace `<NavUser …/>` with `<AppInfoFooter />`.
  - **Cleanup:** delete the files listed under Delete.

- [ ] **Step 3: Implement `AppInfoFooter`**

  - It uses `useQuery(appInfoQuery)`.
  - While loading it renders `Skeleton` (from `@workspace/ui/components/skeleton`).
  - On error it renders the text `App info unavailable`.
  - Font classes: `font-mono` for the path, plus the sidebar tokens.

- [ ] **Step 4: Fix lint**

  Run `pnpm lint`. If ESLint flags only
  `@typescript-eslint/no-unnecessary-condition` or
  `no-unnecessary-type-assertion` in the block files, add the same
  relaxation `packages/ui/eslint.config.js` uses, scoped to those block files.
  Fix any other errors in the code.

- [ ] **Step 5: Update `docs/DESIGN.md` §15**

  Add a subsection "15.1a Adding blocks". It says:
  - blocks are added from `apps/desktop` with `npx shadcn@latest add <block>`;
  - primitives stay in `packages/ui`, and you must decline overwrites;
  - `@/hooks/use-mobile` must be repointed to `@workspace/ui/hooks/use-mobile`.

- [ ] **Step 6: Verify**

  Run: `pnpm --filter desktop generate-routes && pnpm typecheck && pnpm lint && pnpm --filter desktop build && cargo test --workspace`
  Expected: all commands pass.

  Then run `pnpm tauri dev`. Expected:
  - the window shows the dashboard-01 layout: inset sidebar with the "Kemxtri"
    brand, header, 4 KPI cards, the area chart, and the data table with
    sample rows;
  - the sidebar footer shows `Kemxtri v0.0.1` and the data folder;
  - collapsing the sidebar works;
  - headings render in Bricolage Grotesque.

- [ ] **Step 7: Commit**

  Commit as `feat(desktop): use shadcn dashboard-01 block as the app shell`.

---

### Task 8: Docs and the full M0 gate

**Files:**
- Modify:
  - `README.md`: the stack, the `apps/desktop` structure, prerequisites
    (Rust ≥ 1.90 and WebView2), and the scripts `pnpm tauri dev`,
    `pnpm rust:test`, and `pnpm rust:lint`;
  - `docs/DESIGN.md`: every `apps/web` becomes `apps/desktop` (lines 10, 703,
    751, 777, and 780).

**Interfaces:** none.

- [ ] **Step 1: Update the README and DESIGN.md**

  Make the changes listed under Files. Afterwards,
  `grep -rn "apps/web" README.md docs/DESIGN.md` must print nothing.

- [ ] **Step 2: Run the full gate**

  Run: `pnpm format && pnpm typecheck && pnpm lint && pnpm build && pnpm rust:lint && pnpm rust:test`
  Expected:
  - every command passes;
  - the Rust tests cover kernel (9), architecture (6), and desktop (7);
  - `git status` shows no changes from `pnpm format`.

- [ ] **Step 3: Run the app manually**

  Run `pnpm tauri dev`, then close it and launch it again. Expected: the
  dashboard shell appears both times, and the footer shows the version and
  `…\AppData\Roaming\Kemxtri`.

- [ ] **Step 4: Commit**

  Commit as `docs: document desktop app setup and M0 workflow`.
