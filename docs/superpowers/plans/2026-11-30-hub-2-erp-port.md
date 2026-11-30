# Hub Stage 2 — ERP Port Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Revised 2026-11-30 after hub stage 1** (see the spec's Part B "Revision after stage 1"): `kemxtri-server` lives in `apps/web/main/services`, accounts are in Rust (schema `accounts`, no Better Auth), "portal" is now "organizer", the shared crate is `kemxtri-postgres`, and deploy files are in `deploy/dev` and `deploy/prod`.

**Goal:** The ERP modules (partners, inventory, sales, purchasing, finance, reports and the ERP dashboard) run on `kemxtri-server` over PostgreSQL, with one RPC command per current Tauri command. On real-shaped data they give the same results as today's Console.

**Architecture:**

- **Module crates:** each ERP crate keeps its domain and application code. `infrastructure/sqlite.rs` is replaced by `infrastructure/postgres.rs` on `kemxtri_postgres::Tx`, and each module's migrations become one PostgreSQL step 1 that equals today's final SQLite schema.
- **Server:** the composition-root workflows from `apps/native/console/src-tauri/src/workflows` move to `apps/web/main/services/src/services`, and the Tauri commands become RPC commands with the same names.
- **Import:** the `kemxtri-server import` subcommand copies each module's tables from a SQLite file, and each port is checked by comparing outputs.

**Tech Stack:** as hub stage 1.

**Spec:** `docs/superpowers/specs/2026-11-30-platform-hub-design.md` (Part B, stage 2 of 6). **Builds on:** hub stage 1 (merged into `feat/hub`).

## Global Constraints

- **Setup and branches:**
  - Everything in hub stage 1's Global Constraints applies.
  - Work branch `feat/hub-2-erp` from `feat/hub`. Merge into `feat/hub`.
- **What may change:**
  - Use cases do not change. A facade method keeps its name, arguments, rules and errors. Only its constructor changes, from `new(conn: &'a Connection, clock)` to `new(tx: &'a Tx<'b>, clock)`.
  - Console's code is not touched in this stage. It keeps building from `master`'s crates in its own tree only until stage 3, so this branch may leave `apps/native/console` not compiling. In that case, exclude it from the workspace and from `pnpm check` in this stage, and record that in the merge commit.
- **SQLite → PostgreSQL mapping:**

  | SQLite                     | PostgreSQL                     |
  | -------------------------- | ------------------------------ |
  | `INTEGER` (ids/ms/amounts) | `BIGINT`                       |
  | `INTEGER 0/1`              | `BOOLEAN`                      |
  | `TEXT`                     | `TEXT`                         |
  | JSON in `TEXT`             | `JSONB`                        |
  | `REAL`                     | `DOUBLE PRECISION`             |
  | `STRICT`                   | dropped                        |
  | `INSERT OR IGNORE`         | `ON CONFLICT DO NOTHING`       |
  | `INSERT OR REPLACE`        | `ON CONFLICT … DO UPDATE`      |
  | `AUTOINCREMENT`            | `GENERATED ALWAYS AS IDENTITY` |
  | `?1`                       | `$1`                           |
  | `name_key` columns         | kept (no collations)           |

  Table names drop the module prefix inside the module schema: `partners_partners` → `partners.partners`.

- **Audit and concurrency:**
  - Every table gains `changed_by TEXT NOT NULL` and `changed_at_ms BIGINT NOT NULL`, written by the facade from an `Actor` the service passes in (`kemxtri_postgres::Audit { user_id, at_ms }`).
  - Editable records (partners, items, categories, sales and purchasing drafts, accounts, cash/bank accounts, expenses drafts) gain `version BIGINT NOT NULL DEFAULT 1`. Their DTOs gain `version: f64`, and save inputs gain `expected_version: Option<f64>`. `None` skips the check, until stage 3 sends it everywhere.
- **Document numbers:** series counters are read with `SELECT … FOR UPDATE` inside the finalize transaction.
- **Access:** every ERP command is `Access::Internal`. These are `Access::Owner`: finance settings, account create/edit/delete, opening balances, and organizer price publish.
- **Topics:** each command publishes its module topic. Commands that post journals also publish `finance`. Stock-moving commands also publish `inventory`.

## Review Focus

- **Two users finalize two drafts of the same series at the same moment.** They get consecutive numbers, never the same one. → Task 3 check.
- **Two users edit the same draft.** The second save with a stale `expectedVersion` returns Conflict `error.conflict`, and nothing is overwritten. → Task 3 check.
- **A real-shaped database with odd rows:** inactive partners, voided documents, zero-quantity lines, items without category, names with emoji. Import brings them over, and every list/get output matches the SQLite output. → each module's scratch comparison.
- **Amounts at the edges.** Totals near the `TooLarge` limits and negative adjustments keep the exact integers. `BIGINT`, not `INT4`, everywhere money or ms is stored. → Task 5 check.
- **A Sales Order that links a project or wristband missing from the studio directory.** It is refused with today's error key (`error.sales.projectMissing` or the existing equivalent), never stored dangling. → Task 3 check.

---

### Task 1: Import tool skeleton and partners

**Files:**

- New subcommand `kemxtri-server import` in `apps/web/main/services/src/import/` (no separate app; same binary as `create-owner`):
  - `kemxtri-server import --sqlite <copy.db> [--modules partners,…]`, using `DATABASE_URL` like the server;
  - refuses a path inside `%APPDATA%\KEMXTRI`, and refuses a target database whose module tables are non-empty;
  - one function per module, `fn import_<module>(src: &rusqlite::Connection, tx: &Tx, audit: &Audit) -> Result<ImportCount, ImportError>`;
  - prints `module: table rows` per table.
- `crates/modules/partners`:
  - `infrastructure/postgres.rs` with step 1 in schema `partners`;
  - facade on `Tx`;
  - remove the rusqlite dependency.
- `apps/web/main/services/src/rpc/partners.rs`: the 6 commands of `apps/native/console/src-tauri/src/commands/partners.rs`, same names and arguments.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch comparison harness, outside the repo:
  1. `cp %APPDATA%\KEMXTRI\kemxtri.db` → scratch copy. Use `sqlite3 .backup` or Python `backup()`, never a plain file copy of a WAL database.
  2. Import into `kemxtri_scratch_erp`.
  3. Run `master`'s partners facade on the copy (a scratch binary built from a `master` worktree) and print `list(Customer)`, `list(Supplier)` and each `get` as JSON.
  4. Call the RPC commands. The JSON must be equal, ignoring the new `version` field.
- [ ] **Step 3:** Commit `feat(server): partners on PostgreSQL`.

### Task 2: Inventory, studio directory and reservations

**Files:**

- `crates/modules/inventory`: as Task 1, schema `inventory`. The 18 commands of `commands/inventory.rs`.
- **Studio directory, schema `studio`** (created here because inventory and sales need it):
  - `studio.projects(id, name, customer_id, sales_order_id, status, updated_at_ms, changed_by, changed_at_ms)`;
  - `studio.wristbands(id, project_id, name, material, quantity, printed_last_row, export_locked, status, issued_codes, updated_at_ms, changed_by, changed_at_ms)`.

  Owned by a new server module `apps/web/main/services/src/services/studio_directory.rs`. Its migrations live in a new crate `crates/modules/studio-directory` (`kemxtri-studio-directory`, domain-free storage + DTOs).

- **New pure crate `crates/production`** (`kemxtri-production`): move `sheets_to_reserve(quantity: u32, printed_last_row: Option<u32>) -> u32` here from `workflows/stock.rs`, unchanged. Studio uses it in stage 4.
- `apps/web/main/services/src/services/stock.rs`:
  - `sync_reservation(tx, wristband_id)` reads the directory row instead of Studio modules;
  - `rebuild_reservations(tx)`;
  - `wristband_material(...)`, as today's `workflows/stock.rs`.
- Import: inventory tables, plus the directory rows from the SQLite `projects_*`, `dataset_*` and `export_*` tables. `printed_last_row` is computed exactly as `printed_last_row()` does today. Then `rebuild_reservations`.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch comparison on the copy:
  - items, categories, movements;
  - `material_stock` per material;
  - every reservation (wristband, sheets);
  - `stock_value_sen`;
  - `wristband_material` for 3 wristbands.

  All must equal `master`'s output.

- [ ] **Step 3:** Commit `feat(server): inventory and studio directory on PostgreSQL`.

### Task 3: Sales

**Files:**

- `crates/modules/sales`: as Task 1, schema `sales`, keeping `tax_rounding` and every existing column.
- `apps/web/main/services/src/services/sales.rs`: today's `workflows/sales.rs`, with project and wristband lookups through `studio_directory`. Then the 20 commands.
- Number allocation `FOR UPDATE` and `version` on drafts, as in Global Constraints.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch:
  - the comparison for documents per kind, each `get_document`, and related documents;
  - concurrency: two parallel `finalize` calls (two clients, same series) ×20 → 40 distinct consecutive numbers;
  - two saves with the same `expectedVersion` → one 200 and one 409;
  - linking a wristband id that is not in the directory → refused.
- [ ] **Step 3:** Commit `feat(server): sales on PostgreSQL`.

### Task 4: Purchasing

**Files:** `crates/modules/purchasing` as Task 1, schema `purchasing`; `services/purchasing.rs` from `workflows/purchasing.rs`; the 21 commands. Receipts move stock through inventory in the same transaction, as today.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch comparison: documents, receipts, bills and payments made, and stock after a scratch receipt plus void (same as `master` on the same copy).
- [ ] **Step 3:** Commit `feat(server): purchasing on PostgreSQL`.

### Task 5: Finance and the ledger

**Files:**

- `crates/modules/finance`: accounts, cash/bank, expenses and journal storage, schema `finance` (from `infrastructure/schema.sql`).
- `services/ledger.rs`: today's `workflows/ledger.rs`. Every document event posts on the caller's `Tx`.
- `services/finance.rs`, and the 28 commands.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch:
  - comparison of accounts, journal entries and the trial balance per account to the Rupiah;
  - a scratch Invoice with an amount of 3,999,999,999 → journal and totals exact;
  - void → reversal exact.
- [ ] **Step 3:** Commit `feat(server): finance and ledger on PostgreSQL`.

### Task 6: Reports, ERP dashboard and the organizer module

**Files:**

- `services/reports/` from `workflows/reports`; the 5 report commands with the same `utc_offset` arguments.
- `services/dashboard.rs`: the ERP dashboard command, reading the studio directory for its project figures.
- `crates/modules/organizer` (`kemxtri-organizer`, Console's price-table module) storage on PostgreSQL, schema `organizer`, with the price-table commands of `commands/organizer.rs`. The Console ↔ organizer sync and settings commands stay in Console; stage 5 retires them. The server's own organizer SQLite (`apps/web/main/services/src/organizer.rs`, profiles and the published copy) stays as it is until stage 5.

- [ ] **Step 1:** Implement, clippy.
- [ ] **Step 2:** Scratch: every report for each of the last 12 months, plus the dashboard overview, equals `master` on the copy (JSON diff empty).
- [ ] **Step 3:** Commit `feat(server): reports and dashboard on PostgreSQL`.

### Task 7: Docs, gate, merge

- [ ] **Step 1:** Update `apps/web/main/services/README.md` (module schemas, import usage) and update the spec Status line.
- [ ] **Step 2:** `pnpm check`. Expected: green. List any Console exclusion from Global Constraints in the commit.
- [ ] **Step 3:** Whole-branch review + fix pass, then merge into `feat/hub`.
