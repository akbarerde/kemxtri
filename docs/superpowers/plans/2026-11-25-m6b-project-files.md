# M6b Project Export and Import Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One project, with everything needed to reprint it identically, goes to one `.kemxtri` file and back.

**Architecture:**
- Each module lists its per-project tables (`portable_tables()`, kernel type `PortableTable`).
- The composition root's `workflows/project_file.rs` copies those rows with `ATTACH`, from the live DB into a fresh migrated file DB and back.
- Assets travel in the zip.

**Tech Stack:** Rust (rusqlite, zip, serde_json), React (TanStack Query/Router), tauri-plugin-dialog.

**Spec:** `docs/superpowers/specs/2026-11-25-m6b-project-files-design.md`

## Global Constraints

### Rules

- No test files or tooling: verify with scratch crates and CDP checks.
- CDP runs use `KEMXTRI_DATA_DIR` set to a scratch folder. Never use the real data.
- UI copy and docs in English; write "KEMXTRI" in caps.
- Gate:
  - `pnpm format`;
  - `pnpm turbo run typecheck lint build --force`;
  - `pnpm rust:lint`.
- Commit trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

### File format

- Extension `.kemxtri`; filter name "KEMXTRI project".
- Zip entries:
  - `project.json`: `{ app: "KEMXTRI Console", version, createdAtMs, schema: {module: version}, project: { id, name }, wristbands }`;
  - `project.db`;
  - `assets/<sha256>.<pdf|png|jpg>`.

### Messages (exact)

- "This file is not a KEMXTRI project."
- "This project is from a newer KEMXTRI Console."
- Replace confirmation:
  - title: "Replace {name}?";
  - body: "The project on this PC is replaced with the one in the file, including its wristbands, data, canvases and export history.";
  - action: "Replace".
- Toasts:
  - "Project exported";
  - "Project imported";
  - the warning "{n} codes in this project are also used by another project on this PC." (a toast.warning).

## Review Focus

1. **Re-import after deleting the project.** Its retired codes and export runs are still in the DB under the same wristband IDs. The import must succeed and restore them as they were.
2. **A failure halfway through the row copy**, for example a constraint error. Nothing of the project may remain, and other projects must be untouched.
3. **A file from an older schema**, without the merge/export tables. The file is migrated and imported.
4. **A project whose wristbands have no artwork or data yet.** Export and import work.
5. **A project name with characters Windows forbids in file names.** The default file name is still valid.

---

### Task 1: Project files (backend)

**Files:**

- `crates/kernel/src/{lib.rs,portable.rs (new)}`;
- each module's `lib.rs`, with `portable_tables()`;
- `crates/modules/dataset/src/{application/facade.rs,application/ports.rs,infrastructure/sqlite.rs}`, adding `codes_issued_elsewhere`;
- `src-tauri/src/{workflows/project_file.rs (new),commands/project_file.rs (new),workflows/mod.rs,commands/mod.rs,ipc.rs}`;
- `workflows/generate.rs`: `file_safe` becomes `pub(crate)` if needed.

**Interfaces — Produces:**

- `kemxtri_kernel::portable`:
  - `PortableTable { table: &'static str, key: &'static str, owner: Owner }`;
  - `Owner::{Project, Wristband}`.
- The order of `portable_tables()` is the insert order:
  - projects: `projects_projects(id, Project)`, then `projects_wristbands(project_id, Project)`;
  - artwork: `artwork_artworks(wristband_id)`;
  - dataset: `dataset_sources`, `dataset_columns`, `dataset_rows`, `dataset_issued_codes`, `dataset_locks`, `dataset_lock_events`, all keyed by `wristband_id`;
  - merge: `merge_layouts(wristband_id)`;
  - export: `export_runs(wristband_id)`.
- `Datasets::codes_issued_elsewhere(wristband_ids: &[String]) -> Result<u32>`: the distinct active codes of these wristbands that are also issued (any status) to a wristband not in the list.
- Commands:
  - `export_project(project_id, path) -> ProjectFileDto { path, sizeBytes }`;
  - `inspect_project_file(path) -> ProjectFileSummaryDto { projectId, name, wristbands, createdAtMs, version, exists }`;
  - `import_project(path, replace: bool) -> ImportedProjectDto { projectId, sharedCodes }`.
- `import_project` with `exists && !replace` → Conflict "{name} is already on this PC.".

- [ ] **Step 1: Implement.**
  - **Export:**
    - lock the DB;
    - create `<scratch>/project.db` and run `migrate(all_migrations)` on it;
    - `ATTACH` it as `file`;
    - for each table: `INSERT INTO file.t (cols) SELECT cols FROM main.t WHERE key IN (…)`;
    - `DETACH`;
    - zip it through `<target>.partial` and rename into place.
  - **Column lists:** `PRAGMA main.table_info(t)`, leaving out a lone `INTEGER` primary key (a rowid alias).
  - **Import:**
    - open the zip and check it;
    - extract the DB and migrate it;
    - read the project via `Projects` on the file connection; it must hold exactly one project;
    - copy the missing assets;
    - lock the DB, then `ATTACH` the file as `src`;
    - in one transaction:
      - delete by key every row of the incoming wristbands, and of the existing project's wristbands when replacing; delete in reverse table order, then the project rows;
      - insert in order;
    - commit, then `DETACH`;
    - `codes_issued_elsewhere`.
  - **Failure:** the transaction rolls back and the file is detached.
- [ ] **Step 2: CDP checks over IPC** (scratch data folder). Checks:
  1. Export project A (artwork, data, canvas, one Generate run, locked). The zip has the manifest, `project.db` with only A's rows, and A's asset.
  2. A dump of A's rows from every portable table, compared before export and after delete + import: identical. `generatePlan` and `getData().locked` are identical.
  3. Import again without replace → Conflict. With replace → identical again, and other projects are untouched (their dumps are equal).
  4. Refusals: not a zip, no manifest, manifest of another app, zero or two projects in the db, schema dataset 99.
  5. An older file (merge/export tables and their schema rows removed) imports.
  6. An empty project (one wristband, no artwork or data) exports and imports.
  7. Shared code: change one code of a second project to equal one of A's codes, then import A → `sharedCodes` = 1.
  8. Atomicity: a file whose `export_runs` holds a row duplicated within the file → import fails, and A's state is unchanged.
- [ ] **Step 3: Commit** `feat(console): export and import a project file`.

### Task 2: Export and Import in the UI

**Files:**

- `src/features/projects/{project-file.ts (new) or queries.ts}`;
- `src/routes/projects/$projectId/index.tsx`, with the "Export…" button;
- `src/routes/projects/index.tsx`, with the "Import…" button and the confirm dialog;
- `src/lib/ipc/files.ts`: `pickProjectSavePath(defaultName)` and `pickProjectFile()`.

- [ ] **Step 1: Implement.**
  - Export: the save dialog defaults to `<file_safe name>.kemxtri`. The backend returns the default base name in `ProjectFileSummary`… instead, the frontend sanitizes the name with the same character rule.
  - Import, as the spec's UI section describes:
    - after the import, invalidate the `projects` queries and navigate to `/projects/$projectId`;
    - the warning toast when `sharedCodes > 0`.
- [ ] **Step 2: CDP checks** (pickers stubbed):
  1. Export → toast.
  2. Import a new project → toast and navigation.
  3. Import an existing one → confirm → Replace → toast.
  4. Cancel → nothing changes.
  5. An invalid file → toast with the message.
  6. Screenshots.
- [ ] **Step 3: Commit** `feat(console): export and import projects from the UI`.

### Task 3: Acceptance and merge

- [ ] README: a "Project files" paragraph in the data section.
- [ ] Gate, then self-review against the Review Focus.
- [ ] Delete the scratch folders.
- [ ] Fast-forward master and delete the branch.
- [ ] Restart the dev app normally.
- [ ] Update memory.
