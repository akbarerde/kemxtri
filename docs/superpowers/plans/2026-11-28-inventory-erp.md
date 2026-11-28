# Inventory to ERP Standard Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn Inventory into an ERP-grade stock module: sheet-based material reservations and Generate consumption, item codes, moving-average cost, minimum stock, typed movements, Stock Opname, decimal quantities.

**Architecture:** The `kemxtri-inventory` crate owns all stock state (items, movements with cost, reservations, opnames) and exposes facade use cases that take plain numbers. The composition root (`src-tauri/src/workflows/stock.rs`) computes each wristband's sheet reservation from Projects + Datasets + Exports with the same "printed" rule as `generate::plan_on`, and calls the facade inside the caller's transaction. The React Inventory feature gains columns, dialogs and the Stock Opname pages.

**Tech Stack:** Rust (rusqlite, specta/tauri-specta), Tauri 2, React 19, TanStack Router/Query/Table, `@workspace/ui`, `lib/i18n`.

**Spec:** `docs/superpowers/specs/2026-11-28-inventory-erp-design.md`

## Global Constraints

- No test files, test crates or `#[cfg(test)]` in the repo; verify with clippy/typecheck/lint/build, scratch scripts in the session scratchpad, and the app via CDP on a scratch `KEMXTRI_DATA_DIR`.
- Stop the user's dev app before the first code edit; never run checks against `%APPDATA%\KEMXTRI`.
- Applied migration steps (inventory 1–9) never change; add steps 10+.
- No `i64`/`u64` in DTOs: quantities and money cross IPC as `f64` (units / Rupiah), ids as strings.
- Quantities stored as integer thousandths (`*_milli`); money as integer sen (`*_sen`, Rupiah × 100).
- UOMs: `pcs`, `sheet`, `pack`, `roll` whole numbers; `m`, `l`, `kg` up to 3 decimals.
- 1 sheet = 30 wristbands (`kemxtri_merge::SLOTS_PER_SHEET`).
- Item code 1–20 chars, unique ignoring case, proposed as `ITM-0001`.
- Opname number `OPN-YYYY-NNNN`, per calendar year.
- Every UI string in `lib/i18n/en` and `lib/i18n/id`; every new Rust message key in en+id `errors.ts`.
- Gate: `pnpm check` green, then merge `feat/inventory-erp` into `master`.

## Review Focus

- A wristband re-generated with "All rows" after Unlock: reservation returns to the full need, then drops to 0 after the run; On hand drops by the run's sheets each time.
- A wristband whose material isn't an Inventory sheet item: saves and generates with no stock effect and no error.
- Generate when On hand < sheets: refused, no `.pdf`/`.part` file left, no run recorded, no movement.
- Out movement that empties an item: value goes to exactly 0 (no rounding residue); avg cost shows 0.
- Renaming a reserved Material item, or moving its category out of Material: refused with the wristband count.

---

### Task 1: Schema, domain quantities and money

**Files:**
- Modify: `crates/modules/inventory/src/infrastructure/migrations.rs` (append steps 10–13)
- Modify: `crates/modules/inventory/src/domain/mod.rs`

**Interfaces:**
- Produces (domain, `pub(crate)`):
  - `struct Qty(i64)` (milli): `Qty::from_units(units: f64, decimals: bool) -> Result<Qty, DomainError>` (refuses NaN, < 0 unless signed use, > 4 294 967 295 units, more than 3 decimals, any decimals when `decimals == false`), `units(self) -> f64`, `sheets(n: u32) -> Qty`.
  - `struct Money(i64)` (sen): `Money::from_rupiah(rp: f64) -> Result<Money, DomainError>` (≥ 0, ≤ 2 decimals), `rupiah(self) -> f64`.
  - `fn uom_allows_decimals(uom: &str) -> bool` (`m`, `l`, `kg`).
  - `const SUPPORTED_UOMS: [&str; 7] = ["pcs","sheet","pack","roll","m","l","kg"]`.
  - `enum MovementKind { In, Out, Opname, Production }` with `as_str()`/`parse()` for `in|out|opname|production`.
  - `Item` gains `code: String`, `min_stock: Qty`, `on_hand: Qty`, `value: Money`, `reserved: Qty`; `stock_on_hand: u32` is removed.
- Step 10: `inventory_items` add `code TEXT`, `code_key TEXT`, `min_stock_milli INTEGER NOT NULL DEFAULT 0`; backfill `ITM-` + 4-digit sequence ordered by `created_at_ms, id`; `CREATE UNIQUE INDEX inventory_items_by_code ON inventory_items(code_key)`.
- Step 11: rebuild `inventory_stock_movements` as `(id INTEGER PK, item_id, item_code, item_name, item_category, kind TEXT CHECK IN (...), qty_milli INTEGER NOT NULL CHECK (qty_milli != 0), balance_after_milli INTEGER NOT NULL CHECK (>= 0), unit_cost_sen INTEGER NOT NULL DEFAULT 0, value_sen INTEGER NOT NULL DEFAULT 0, value_after_sen INTEGER NOT NULL DEFAULT 0 CHECK (>= 0), reference TEXT NOT NULL DEFAULT '', ref_kind TEXT, ref_id TEXT, note TEXT NOT NULL, recorded_at_ms INTEGER NOT NULL) STRICT`; copy old rows with `kind = CASE WHEN delta > 0 THEN 'in' ELSE 'out' END`, `qty_milli = delta * 1000`, `balance_after_milli = balance_after * 1000`, `item_code` from the item (or `''`), `reference = ''`; recreate the `(item_id, id)` index.
- Step 12: `CREATE TABLE inventory_reservations (wristband_id TEXT PK, item_id TEXT NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT, qty_milli INTEGER NOT NULL CHECK (qty_milli > 0)) STRICT` + index by item; `DROP TABLE IF EXISTS inventory_wristband_allocations` (reservations are rebuilt from wristbands at startup, Task 3).
- Step 13: `inventory_opnames (id TEXT PK, number TEXT NOT NULL UNIQUE, status TEXT CHECK IN ('draft','posted'), note TEXT NOT NULL DEFAULT '', created_at_ms, posted_at_ms NULL)` and `inventory_opname_lines (opname_id REFERENCES inventory_opnames(id) ON DELETE CASCADE, item_id REFERENCES inventory_items(id) ON DELETE RESTRICT, counted_milli INTEGER NOT NULL CHECK (>= 0), system_milli INTEGER NULL, PRIMARY KEY (opname_id, item_id)) STRICT`.

- [ ] **Step 1:** Write steps 10–13 and the domain types above.
- [ ] **Step 2:** Scratch check (scratchpad, not committed): copy the scratch `kemxtri.db`, apply steps 10–13 with Python `sqlite3` in a transaction, assert codes `ITM-0001..` exist, movements copied with `qty_milli = delta*1000`, allocations table gone. Expected: all asserts pass.
- [ ] **Step 3:** `cargo check -p kemxtri-inventory` compiles only after Task 2 (sqlite layer); commit both together.

### Task 2: Inventory facade — items, costing, reservations, consumption

**Files:**
- Modify: `crates/modules/inventory/src/infrastructure/sqlite.rs`, `application/{dto,facade,error}.rs`, `lib.rs`
- Modify: `apps/native/console/src-tauri/src/commands/inventory.rs`, `src-tauri/src/ipc.rs`
- Modify: `apps/native/console/src/lib/i18n/{en,id}/errors.ts`

**Interfaces:**
- Consumes: Task 1 domain types.
- Produces (public):
  - `ItemInput { code: String, name, category, uom, specifications, min_stock: f64 }`.
  - `ItemDto { id, code, name, category, uom, specifications, min_stock: f64, on_hand: f64, reserved: f64, available: f64, avg_cost: f64, stock_value: f64, created_at_ms: f64, updated_at_ms: f64 }`.
  - `enum MovementKindDto { In, Out, Opname, Production }` (camelCase).
  - `StockMovementInput { kind: StockDirection /* In|Out, existing enum */, quantity: f64, unit_cost: f64, reference: String, note: String }`.
  - `StockMovementDto { id, item_code, item_name, item_category, kind: MovementKindDto, quantity: f64 /* signed */, balance_after: f64, unit_cost: f64, value: f64 /* signed */, reference, note, recorded_at_ms: f64 }`.
  - `MaterialStockDto { item_name: String, on_hand: f64, available: f64 }`.
  - `Inventory::next_item_code(&self) -> Result<String, InventoryError>` (first unused `ITM-NNNN`).
  - `Inventory::material_stock(&self, material: &str, excluding_wristband: Option<&str>) -> Result<Option<MaterialStockDto>, InventoryError>` — `None` unless `material` names a Material item with UOM `sheet`; `available` adds back the excluded wristband's own reservation.
  - `Inventory::reserve_sheets(&self, wristband_id: &str, material: &str, sheets: u32) -> Result<(), InventoryError>` — upsert, or delete when `sheets == 0` or no sheet material.
  - `Inventory::release_reservation(&self, wristband_id: &str) -> Result<(), InventoryError>`.
  - `Inventory::clear_reservations(&self) -> Result<(), InventoryError>` (startup rebuild).
  - `Inventory::check_sheets(&self, material: &str, sheets: u32) -> Result<(), InventoryError>` and `Inventory::consume_sheets(&self, material: &str, sheets: u32, reference: &str, wristband_id: &str) -> Result<(), InventoryError>` (a `production` movement, `ref_kind = "wristband"`); both no-ops when not a sheet material; both fail with `InventoryError::ShortStock { name: String, needed: f64, on_hand: f64 }` → key `error.inventory.shortStock` ("{name}: {needed} sheets needed, {onHand} in stock. Record Stock in first.").
  - New errors: `DuplicateCode { code }`, `ItemReserved { name, wristbands: u32 }` (rename, move out of Material, delete), `InvalidQuantity { field }` mapping Qty/Money domain errors to field messages.
- Costing rule (moving average, value never negative): In → `value += qty × unit_cost`; Out/Production/negative Opname → `value -= round(qty × value / on_hand)`, and `value = 0` when the new on hand is 0. Avg cost = `value / on_hand` (0 when on hand is 0).
- `update_item` and `update_category` refuse (`ItemReserved`) a name change, or leaving Material, while `inventory_reservations` points to the item (or to any item of the category); `delete_items` refuses reserved items and items with On hand > 0.
- Remove `sync_wristband_stock`, `release_wristband_stock`, `MaterialAllocated`, allocation repo functions.

- [ ] **Step 1:** Implement repository + facade + DTOs as above; `list_items` reads on hand/value from each item's newest movement and reserved as `SUM(qty_milli)` of its reservations.
- [ ] **Step 2:** Add the commands `next_inventory_item_code` and keep the existing command names; register in `ipc.rs`.
- [ ] **Step 3:** `cargo clippy --workspace --all-targets -- -D warnings` (Task 3 removes the old workflow calls in the same commit if needed to compile). Expected: clean.
- [ ] **Step 4:** Scratch costing check: a tiny Python model of the costing rule run against the scenario In 100 @ 1 000, In 50 @ 1 300, Out 30, Out 120 → value after each step `100 000.00`, `165 000.00`, `132 000.00`, `0.00`; compare with the app's Stock history in Task 5's CDP run.

### Task 3: Composition root — reservations and Generate consumption

**Files:**
- Create: `apps/native/console/src-tauri/src/workflows/stock.rs`
- Modify: `workflows/{mod,wristband,dataset,cascade,project_file,generate,backup}.rs`, `src-tauri/src/lib.rs`, `commands/projects.rs` (or wherever wristband commands live) for the new query command

**Interfaces:**
- Consumes: Task 2 facade.
- Produces:
  - `pub(crate) fn sheets_to_reserve(quantity: u32, printed_last_row: Option<u32>) -> u32` — `None` → `quantity.div_ceil(30)`; `Some(r)` → `quantity.saturating_sub(r).div_ceil(30)`.
  - `pub(crate) fn sync_reservation(conn: &Connection, wristband_id: &str) -> Result<(), CommandError>` — reads the wristband (Projects), `printed = if Datasets::is_export_locked { Exports::last_printed } else { None }` (exactly as `generate::plan_on`), calls `reserve_sheets`.
  - `pub fn rebuild_reservations(conn: &Connection) -> Result<usize, CommandError>` — `clear_reservations` then `sync_reservation` for every wristband; called at startup next to `remove_orphan_runs` in `lib.rs` (log, never fatal) and after a restore in `backup.rs`.
  - Command `wristband_material_stock(wristband_id: Option<String>, material: String, quantity: u32) -> Option<WristbandMaterialDto { item_name, needed: f64, available: f64 }>` — `needed` = `sheets_to_reserve` with the wristband's printed row (none for a new wristband); `available` from `material_stock(material, wristband_id)`.
- Call sites: replace every `sync_stock` with `sync_reservation` (wristband create/update, dataset import/append/resize/edit); `unlock_data` workflow calls `sync_reservation` after `datasets.unlock`; `delete_wristband`/`delete_project`/project import call `release_reservation` instead of `release_stock`, and project import calls `sync_reservation` for each imported wristband after the tables are copied.
- Generate: after building the `Job` and **before** `build_pdf`, `check_sheets(material, pages.len())`; in the recording transaction, after `Exports::record`, `consume_sheets(material, pages.len(), "<Project> · <Wristband> · sheets a–b" /* "sheet a" when a == b */, id)` then `sync_reservation(conn, id)`; any error there removes the `.part` files (existing path).

- [ ] **Step 1:** Implement `stock.rs` and rewire the call sites; delete `wristband::sync_stock`, `release_stock`, `stock_note`.
- [ ] **Step 2:** `cargo clippy --workspace --all-targets -- -D warnings` and `pnpm bindings` (regenerates `bindings.ts`). Expected: clean; bindings contain `wristbandMaterialStock`, `nextInventoryItemCode`.
- [ ] **Step 3:** Commit Tasks 1–3: `feat(inventory): sheet reservations, Generate consumption, codes and moving-average cost`.

### Task 4: Stock Opname backend

**Files:**
- Create: `crates/modules/inventory/src/application/opname.rs` (facade methods on `Inventory` in an `impl` block)
- Modify: `dto.rs`, `sqlite.rs`, `error.rs`, `lib.rs`, `commands/inventory.rs`, `ipc.rs`, `errors.ts` (en/id)

**Interfaces:**
- Produces:
  - `OpnameSummaryDto { id, number, status: OpnameStatus /* draft|posted */, note, created_at_ms: f64, posted_at_ms: Option<f64>, counted_items: u32, difference_value: f64 }`.
  - `OpnameDto { id, number, status, note, created_at_ms, posted_at_ms, lines: Vec<OpnameLineDto { item_id, item_code, item_name, item_category, uom, on_hand: f64 /* system qty: live while draft, snapshot when posted */, counted: f64, difference: f64 }> }`.
  - `OpnameInput { note: String, lines: Vec<OpnameLineInput { item_id: String, counted: f64 }> }`.
  - `Inventory::{list_opnames, get_opname(id), create_opname(note) -> OpnameDto, save_opname(id, OpnameInput), post_opname(id), delete_opname(id)}`; posted opnames refuse save/delete (`OpnamePosted`); post writes one `opname` movement per non-zero difference (`reference = number`, `ref_kind = "opname"`), all in one transaction; numbering `OPN-<year of created_at>-NNNN`.
  - Commands `list_inventory_opnames`, `get_inventory_opname`, `create_inventory_opname`, `save_inventory_opname`, `post_inventory_opname`, `delete_inventory_opname`.

- [ ] **Step 1:** Implement; `cargo clippy …` and `pnpm bindings`. Expected: clean.
- [ ] **Step 2:** Commit `feat(inventory): Stock Opname documents`.

### Task 5: Inventory UI

**Files:**
- Modify: `apps/native/console/src/features/inventory/{inventory-table,item-dialog,stock-movement-dialog,stock-history,queries}.tsx|ts`, `src/routes/inventory.tsx`, `lib/i18n/{en,id}/inventory.ts`
- Create: `src/features/inventory/format.ts` — `formatQty(value: number, uom: string, t)`, `formatMoney(value: number, t)` (Rp, grouping per language, up to 2 decimals), `allowsDecimals(uom: string): boolean`.

- [ ] **Step 1:** Table columns Code, Item, Category, On hand, Reserved, Available, UOM, Avg cost, Stock value, Status (Out of stock / Low stock / In stock by the spec's rule); filter matches code too.
- [ ] **Step 2:** Item dialog: Code (prefilled from `nextInventoryItemCode` on Add), Minimum stock, UOM select with the seven UOMs; quantity inputs accept decimals only for `m`/`l`/`kg`.
- [ ] **Step 3:** Stock in: Quantity, Unit cost (Rp, required, may be 0), Reference, Note. Stock out: Quantity, Reference, Note.
- [ ] **Step 4:** Stock history: columns Recorded at, Code, Item, Type, Quantity (signed), Balance after, Unit cost, Value, Reference, Note; a Type filter (All / In / Out / Opname / Production).
- [ ] **Step 5:** `pnpm --filter console typecheck && pnpm --filter console lint`. Expected: clean.
- [ ] **Step 6:** CDP run on scratch data: add an item, Stock in 100 @ 1 000 then 50 @ 1 300, Out 30, Out 120; read the table and history; values must match Task 2's model. Commit `feat(inventory): ERP columns, cost and typed history`.

### Task 6: Stock Opname UI

**Files:**
- Delete: `src/routes/stock-opname.tsx` (Soon); Create: `src/routes/stock-opname/index.tsx`, `src/routes/stock-opname/$opnameId.tsx`, `src/features/inventory/opname-*.tsx`
- Modify: `src/components/nav-erp.tsx` only if the sub-link needs `activeOptions` (path stays `/stock-opname`)

- [ ] **Step 1:** List page: Number, Date, Status badge, Items counted, Difference value; **New opname** creates a draft and opens it.
- [ ] **Step 2:** Opname page: all items with Code, Item, Category, UOM, On hand, Counted input (blank = not counted), Difference; category filter; **Save draft**, **Post** (confirm dialog naming how many items change), **Delete** (draft only); posted = read-only.
- [ ] **Step 3:** typecheck + lint; CDP: count one item 5 below On hand, post, check the `opname` movement and the new On hand. Commit `feat(inventory): Stock Opname pages`.

### Task 7: Wristband form hint and Generate error

**Files:**
- Modify: `src/features/projects/wristband-form.tsx`, Generate dialog component (where Generate errors are shown), i18n `wristband.ts` / `generate.ts`

- [ ] **Step 1:** Under Material/Quantity, query `wristbandMaterialStock(wristbandId, material, quantity)` (debounced on quantity); show "Needs {needed} sheets · Available {available}" (warning tone when needed > available), or "Not stocked in sheets" when the query returns `null` for a known material, nothing for no material.
- [ ] **Step 2:** Generate's `shortStock` error shows its message with an **Open Inventory** link.
- [ ] **Step 3:** typecheck + lint; CDP on scratch data: wristband 1 000 pcs on Art Paper with 20 sheets → hint "Needs 34 sheets · Available 20", Generate refused, no file in the output folder; Stock in 20 → Generate succeeds, On hand 6, Reserved 0. Commit `feat(projects): material sheets hint and short-stock Generate`.

### Task 8: Docs, gate, merge

- [ ] **Step 1:** Update `README.md` (Inventory paragraph), `docs/superpowers/specs/2026-11-28-inventory-stock-design.md` (header note: superseded by the ERP design), ERP skeleton spec (Stock Opname → Works).
- [ ] **Step 2:** `pnpm check` from the repo root. Expected: green.
- [ ] **Step 3:** Final whole-branch review, fixes, merge `feat/inventory-erp` into `master`, restart the user's dev app (its startup migrates the real DB: codes ITM-0001..0003, no movements to convert).
