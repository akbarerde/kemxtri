# R1 Details & Data Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Wristbands are added and edited in modals (with Description and Material), their page has Artwork · Data tabs, and their data is a table of any columns, imported from a file or created as UID / Sequential Number / Static columns.

**Architecture:** `kemxtri-projects` gains description and material and loses the add-on flags (schema v2). `kemxtri-dataset` is reworked from M3's fixed QR/number records into column definitions plus rows of text cells (schema v2), keeping the issued-code registry and the lock. The composition root keeps quantity and data in step. The frontend replaces the Settings page with modals and rebuilds the Data tab.

**Tech Stack:** Rust (rusqlite, csv, calamine, rand, serde_json), Tauri 2 + tauri-specta, React + TanStack Router/Query/Table v9, Base UI shadcn components.

**Spec:** `docs/superpowers/specs/2026-11-24-flow-redesign-design.md` (amends `2026-11-23-wristband-vdp-design.md`)

## Global Constraints

- No test files or test tooling: verify with scratch crates/scripts in the session scratchpad and CDP checks against the dev app (user rule).
- UI copy and docs in English; write "KEMXTRI" in caps.
- Wristband: Name 1–120; Description 0–500 (optional); Category 1–40; Material 1–40 on input (stored rows from before R1 may hold ""); Quantity 1–100,000; Security cut left/right.
- Columns: name 1–40 characters, unique per wristband ignoring case; at most 20 created columns; imported files at most 50 columns and 100,000 rows.
- UID: prefix 0–4 of `A–Z0–9`; text = prefix + ("-" if prefix not empty) + 4–10 uppercase hex characters (default 10); capacity 16^length ≥ 10 × rows; unique against every code in `dataset_issued_codes`.
- Sequential Number: prefix 0–4 of `A–Z0–9`; text = prefix + ("-" if prefix not empty) + number zero-padded to 1–6 digits (default 6); first number 0–999,999 (default 1); first + rows − 1 must fit the digits.
- Static: 1–40 characters of letters, digits and spaces; the same on every row.
- Default prefix: the category's letters and digits, upper case, first 4 (empty when none).
- Messages (exact):
  - "Add at least one column."
  - "Give each column a name."
  - "Column names must be unique."
  - "At most 20 columns."
  - "A prefix has at most 4 letters or digits."
  - "Use 4 to 10 hexadecimal characters."
  - "Use 1 to 6 digits."
  - "The first number must be 0 to 999,999."
  - "Numbers up to {last} need {needed} digits."
  - "This format can't make {rows} unique codes. Use more hexadecimal characters."
  - "Static text uses 1 to 40 letters, digits and spaces."
  - "This file is empty." / "This file can't be read." / "A file can have at most 100,000 rows." / "A file can have at most 50 columns."
  - "The quantity follows the imported data. Import a new file to change it."
  - Locked: "This wristband was exported, so its {what} can't change. Unlock it first." (`what` = "data", "artwork", "security cut", "quantity").
- Codes CSV / data CSV: UTF-8, no BOM, CRLF, header = column names, values quoted only when needed.
- Gate after each task: `pnpm format`, `pnpm turbo run typecheck lint build --force`, `pnpm rust:lint`.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; never push.

## Review Focus

1. Changing the quantity of a wristband with created data: rows grow with fresh UIDs and continuing numbers; shrinking retires the removed UIDs.
2. Replacing data (import over created, create over imported) retires the old UIDs and leaves no orphan rows or columns.
3. Importing a file whose header row is missing or whose rows are ragged (fewer cells than columns): short rows are padded with "".
4. A locked wristband refuses data, security-cut, artwork and quantity changes through every command, not only in the UI.
5. Deleting a wristband or project removes its columns and rows and retires its UIDs.

---

### Task 1: Projects v2 (description, material, no add-on flags)

**Files:**
- Modify: `crates/modules/projects/src/domain/{wristband.rs,mod.rs}`, `application/{dto.rs,facade.rs}`, `infrastructure/{migrations.rs,sqlite.rs}`

**Interfaces:**
- Produces: `WristbandInput { name, description, category, material, quantity, security_cut }`; `WristbandDto { id, project_id, project_name, name, description, category, material, quantity, security_cut, status, created_at_ms, updated_at_ms }`; `Projects::list_materials() -> Result<Vec<String>>` (distinct non-empty, sorted case-insensitively, like `list_categories`).

- [ ] **Step 1:** Domain: add `Description` (bounded 0–500, may be empty) and `Material` (bounded 1–40 on input; `Material::stored(raw)` accepts "" for old rows); `WristbandSettings` gets `description`, `material`, drops `qr_code`, `sequential_number`.
- [ ] **Step 2:** Migration v2:
  ```sql
  ALTER TABLE projects_wristbands ADD COLUMN description TEXT NOT NULL DEFAULT '';
  ALTER TABLE projects_wristbands ADD COLUMN material TEXT NOT NULL DEFAULT '';
  ALTER TABLE projects_wristbands DROP COLUMN qr_code;
  ALTER TABLE projects_wristbands DROP COLUMN sequential_number;
  ```
- [ ] **Step 3:** DTOs, repository and facade follow; add `list_materials`.
- [ ] **Step 4:** Verify with scratch crate `r1t1`: migrate v1 → v2 on a DB holding a v1 wristband (material "" afterwards, add-on columns gone); add/update with description and material; empty material refused; `list_materials` dedupes. Expected: `ALL CHECKS PASSED`. `pnpm rust:lint` will fail until Task 3 updates the composition root — run `cargo clippy -p kemxtri-projects -- -D warnings` instead.
- [ ] **Step 5:** Commit `feat(projects): wristband description and material; drop add-on flags`.

### Task 2: Dataset v2 (columns and rows)

**Files:**
- Modify/replace in `crates/modules/dataset/src/`: `domain/` (keep `alphabet`, `generator`; replace `qr_format`, `number_format`, `defaults`, `import_rules` with `column.rs`, `defaults.rs`), `application/{dto,error,ports,facade,table}.rs`, `infrastructure/{migrations,sqlite,table_file}.rs`, `lib.rs`; `Cargo.toml` (+ `serde_json`, added to workspace deps).

**Interfaces:**
- Produces (application):
  - `ColumnKindDto` = `Uid { prefix: String, length: u32 }` | `Sequential { prefix: String, digits: u32, start: u32 }` | `Static { value: String }` | `Imported` (serde tag `kind`, camelCase).
  - `ColumnInput { name: String, kind: ColumnKindDto }`; `ColumnDto { name: String, kind: ColumnKindDto }`.
  - `DataSourceDto` = `"imported" | "created"`.
  - `DataDto { wristband_id, source: Option<DataSourceDto>, file_name: Option<String>, columns: Vec<ColumnDto>, row_count: u32, locked: bool, locked_at_ms: Option<f64> }`.
  - `RowDto { no: u32, cells: Vec<String> }`; `RowsPageDto { total: u32, rows: Vec<RowDto> }`.
  - `TablePreviewDto { columns: Vec<String>, samples: Vec<Vec<String>>, row_count: u32, has_header: bool }` (samples = first 3 data rows per column, header names or "Column A"…).
  - `Datasets` facade: `data(w)`, `check_columns(columns, rows) -> Result<()>`, `create(w, p, columns, rows) -> Result<()>`, `import(w, p, file_name, header: Vec<String>, rows: Vec<Vec<String>>) -> Result<()>`, `resize(w, p, rows) -> Result<()>` (created data only; no-op without data), `rows(w, offset, limit) -> RowsPageDto` (limit ≤ 1,000), `csv(w) -> String`, `row_one(w) -> Option<RowDto>`, `lock`, `unlock`, `is_locked`, `remove(w)`, `issued_count()`, `source(w) -> Option<DataSourceDto>`.
  - `read_table(path) -> TablePreviewDto`, `table_data(path, has_header) -> (Vec<String>, Vec<Vec<String>>)` (rows padded to the column count; trailing empty rows dropped).
  - `default_prefix(category) -> String`.
- Storage (migration v2): drop `dataset_qr_setups`, `dataset_number_formats`, `dataset_records`; create
  ```sql
  CREATE TABLE dataset_sources (wristband_id TEXT PRIMARY KEY NOT NULL, project_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('imported', 'created')), file_name TEXT,
    row_count INTEGER NOT NULL CHECK (row_count BETWEEN 1 AND 100000), updated_at_ms INTEGER NOT NULL) STRICT;
  CREATE TABLE dataset_columns (wristband_id TEXT NOT NULL, position INTEGER NOT NULL, name TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('uid', 'sequential', 'static', 'imported')),
    prefix TEXT, length INTEGER, digits INTEGER, start INTEGER, value TEXT,
    PRIMARY KEY (wristband_id, position)) STRICT;
  CREATE TABLE dataset_rows (wristband_id TEXT NOT NULL, no INTEGER NOT NULL CHECK (no >= 1),
    cells TEXT NOT NULL, PRIMARY KEY (wristband_id, no)) STRICT;
  ```
  `cells` is a JSON array of strings. `dataset_issued_codes` and the lock tables stay; generated UIDs are registered with `source = 'generated'`.

- [ ] **Step 1:** Domain `column.rs`: validated `ColumnSpec` / `ColumnKind` with the Global Constraints rules and messages; `text(no, rng-provided uid)`; capacity and digit checks against a row count.
- [ ] **Step 2:** Storage and facade (all mutations inside `atomically`; replace = retire old UIDs, delete columns and rows, insert new; resize = append rows (fresh UIDs from the generator, sequential continuing, static) or delete rows above the new count and retire their UIDs).
- [ ] **Step 3:** Table reader: reuse `read_rows`; header detection = every first-row cell filled and at least one column whose first cell differs in kind (text vs number-like/code-like) from the cells below; limits and messages above.
- [ ] **Step 4:** Verify with scratch crate `r1t2`: create 10,000 rows with UID + Sequential + Static (distinct UIDs, `VVIP-000001`…`VVIP-010000`, registry 10,000); resize up 10,005 / down 9,990 (retired 15 ... registry counts); replace with import (all UIDs retired, columns = file header); ragged rows padded; header detection on a file with/without header; capacity and digits messages; locked refusals; `csv` CRLF with header. Expected `ALL CHECKS PASSED`; `cargo clippy -p kemxtri-dataset -- -D warnings` clean.
- [ ] **Step 5:** Commit `feat(dataset): data columns and rows (import, UID, sequential, static)`.

### Task 3: Composition root

**Files:**
- Modify: `apps/native/console/src-tauri/src/{commands/dataset.rs,commands/projects.rs,commands/artwork.rs,workflows/dataset.rs,workflows/wristband.rs,workflows/preview.rs,workflows/cascade.rs,workflows/dashboard.rs,ipc.rs,error.rs}`

**Interfaces:**
- Consumes: Tasks 1–2.
- Produces commands (bindings): `get_data(wristbandId) -> DataDto`, `preview_data_file(path) -> TablePreviewDto`, `import_data_file(wristbandId, path, hasHeader) -> DataDto`, `create_data(wristbandId, columns: ColumnInput[]) -> DataDto`, `check_data_columns(wristbandId, columns) -> null` (validation only), `list_data_rows(wristbandId, offset, limit) -> RowsPageDto`, `export_data_csv(wristbandId, path) -> null`, `unlock_data(wristbandId) -> DataDto`, `list_materials() -> string[]`, `default_prefix(category) -> string` (or computed in TS — builder's choice, keep one source).
- Rules: import sets the wristband quantity to the row count in the same transaction; create uses the wristband quantity; `update_wristband` changing quantity resizes created data, is refused for imported data with the quantity message, and is refused while locked; security cut and artwork changes refused while locked; the wristband preview draws the artwork only (no sample codes) until R3.

- [ ] **Step 1:** Implement; remove M3 dataset commands and the add-on code paths; register commands; run the debug app once to regenerate `bindings.ts`.
- [ ] **Step 2:** Verify over CDP with the bindings: import a CSV → quantity = rows; create 3 columns → rows = quantity; quantity change resizes; imported quantity change refused; locked refusals (set the lock with a scratch SQL or `Datasets::lock` through a scratch command path); delete wristband → rows gone, UIDs retired; `pnpm rust:lint` green.
- [ ] **Step 3:** Commit `feat(console): data commands and quantity rules for data columns`.

### Task 4: Modals and tabs

**Files:**
- Create: `src/features/projects/{edit-project-dialog.tsx,wristband-dialog.tsx,material-field.tsx}`
- Modify: `src/features/projects/{wristband-form.tsx,schemas.ts,queries.ts,wristband-steps.tsx,wristbands-table.tsx,wristband-quick-view.tsx}`, `src/routes/projects/$projectId/index.tsx`, `src/routes/projects/$projectId/wristbands/$wristbandId/{route.tsx,index.tsx}`, `src/features/artwork/artwork-step.tsx`
- Delete: `src/routes/projects/$projectId/wristbands/new.tsx`

- [ ] **Step 1:** Edit Project modal (name, description) replaces the inline edit on the project page.
- [ ] **Step 2:** Wristband modal (add and edit): Name, Description (textarea), Category (`CategoryField`), Material (`MaterialField`, same chip suggestions from `list_materials`), Quantity (read-only with the hint when the data is imported; disabled while locked). "Add Wristband" creates and navigates to `…/$wristbandId/artwork`; "Save" on edit. Every "Add wristband" button and row action opens it.
- [ ] **Step 3:** Wristband page: header with name, category · material, status, **Edit** and **Delete**; tabs **Artwork · Data**; the index route redirects to `artwork`; row menus and quick view drop Settings and add-ons and show Material.
- [ ] **Step 4:** Artwork tab: a "Security cut" Left/Right toggle under the preview (saves at once via `update_wristband`, disabled while locked), and the 25 mm security-cut zone shaded on the preview at the chosen end.
- [ ] **Step 5:** Verify over CDP: add through the modal (validation messages, navigation), edit, quantity hint when imported, security cut toggle saves and moves the shaded zone, tabs follow the URL; light and dark.
- [ ] **Step 6:** Commit `feat(console): project and wristband modals, Artwork · Data tabs`.

### Task 5: Data tab

**Files:**
- Replace `src/features/dataset/*` with: `queries.ts`, `data-step.tsx`, `import-data-dialog.tsx`, `create-data-dialog.tsx`, `column-format.ts` (TS mirror of the column rules and messages, live examples), `data-table-view.tsx`, `lock-banner.tsx` (kept)
- Modify: `src/lib/ipc/files.ts` (`pickDataFile`, generic `onFileDrop(extensions, handlers)`)

- [ ] **Step 1:** Empty state: drop zone "Drop an XLSX or CSV file here" with **Choose file…** and **Create Data**.
- [ ] **Step 2:** Import dialog: file name, column names with sample values, "The first row is a header" checkbox, row count; **Import** (warns that the quantity becomes the row count).
- [ ] **Step 3:** Create Data dialog: a list of column rows — name, format select (UID / Sequential Number / Static), the format's fields (prefix, hexadecimal characters / digits + first number / text), live example; **Add Column**, remove per row; errors inline with the exact messages; **Create {quantity} rows**.
- [ ] **Step 4:** Data view: toolbar with the source ("Imported from tickets.xlsx" / "Created"), row count, Customize Columns, **Replace data** menu (Import file… / Create Data…, confirm when UIDs would be retired), **Export CSV**; the shared data table with one column per data column, server pages (10/20/50/100); lock banner when locked (Replace hidden).
- [ ] **Step 5:** Verify over CDP: drop/choose CSV and XLSX (with and without header), create UID + Sequential + Static ×2 (6 columns) for quantity 1,000, paging, export CSV header and CRLF, replace flow, validation messages, locked state; light and dark.
- [ ] **Step 6:** Commit `feat(console): data tab with import and Create Data`.

### Task 6: Acceptance and merge

- [ ] **Step 1:** Acceptance (scratch crate on a fresh DB + CDP): a project with two wristbands — one imported (XLSX, 4 columns, 2,000 rows), one created (UID, Sequential, Static, 10,000 rows) — survives an app restart; UIDs distinct across both and the registry; quantity rules hold.
- [ ] **Step 2:** README (routes, dataset description) and the M3 notes in the old spec marked as superseded where the redesign replaces them.
- [ ] **Step 3:** Full gate; fast-forward `master` (`git fetch . feat/r1-details-data:master`), delete the branch, restart the dev app normally, update the memory note.
