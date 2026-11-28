# Purchasing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Purchase Orders, Goods Receipts (stock in), Bills and Payments Made working end to end, with a printable PO.

**Architecture:** A new `kemxtri-purchasing` crate owns the documents, numbering, statuses and amounts (snapshots in, no cross-module reads); `kemxtri-inventory` gains receive/return functions; `src-tauri/src/workflows/purchasing.rs` validates suppliers and items, moves stock, and guards deletions.

**Tech Stack:** Rust (rusqlite, serde, specta, thiserror), Tauri 2 + tauri-specta, React 19, TanStack Router/Query/Table/Form, zod, `@workspace/ui`, `lib/i18n`.

**Spec:** `docs/superpowers/specs/2026-11-29-purchasing-design.md` (and `2026-11-29-sales-design.md` for the shared document rules)

## Global Constraints

- No test files, test crates, `#[cfg(test)]` or test tooling. Verify with `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --filter console typecheck`, `pnpm --filter console lint`, scratch scripts outside the repo, and the app over CDP on a scratch `KEMXTRI_DATA_DIR`.
- Never touch `%APPDATA%\KEMXTRI`; restore shared WebView localStorage keys you change (`kemxtri.language` is `en`).
- Tables start with `purchasing_`; the crate never reads other modules' tables.
- Money integer sen; Inventory quantities integer thousandths (`f64` units in DTOs, decimals only for m/l/kg); rates/discounts basis points; rounding half away from zero via i128 (`inventory::facade::mul_div` pattern).
- Numbers `PO|GR|BILL|PAY-YYYY-NNNN` by local year (UI offset), never reused.
- Field limits as in the Sales spec; supplier invoice number 0–60 (required to Post).
- EN + ID (`lib/i18n/{en,id}/purchasing.ts`, `errors.ts`); design tokens only; brand KEMXTRI; write `\` with the Write tool or Python `chr(92)`.
- Gate: `pnpm check` at the repo root.

## Review Focus

- Receive 60 of 100 sheets @ Rp 1.000 with 10% discount → Inventory +60 at Rp 900/sheet, avg cost updates; PPN never enters the stock value.
- Void that receipt after 30 sheets were consumed by Generate: refused (on hand 30 < 60); with stock untouched: on hand and value return exactly.
- PO Closed only when fully received and fully billed; cancelling after a receipt is refused.
- Deleting a supplier or an Inventory item used by any purchasing document is refused with the count.
- Decimal quantities only for m/l/kg items; a PO line for a sheet item refuses 1,5.

---

### Task 1: Inventory receive/return

**Files:** `crates/modules/inventory/src/application/facade.rs` (+ exports in `lib.rs`).

- [ ] **Step 1:** `pub fn receive_stock(&self, item_id: &str, quantity: f64, unit_cost_sen: i64, reference: &str, ref_id: &str) -> Result<(), InventoryError>` (In at `Pricing::AtCost`, `ref_kind = "goods_receipt"`, quantity validated by the item's UOM) and `pub fn return_received_stock(&self, item_id: &str, quantity: f64, value_sen: i64, reference: &str, ref_id: &str) -> Result<(), InventoryError>` (Out of exactly `value_sen`: add a `Pricing::Value`-like path for issues, refuse `InsufficientStock`). Both in one savepoint.
- [ ] **Step 2:** clippy clean; commit `feat(inventory): receive and return purchased stock`.

### Task 2: `kemxtri-purchasing` crate

**Files:** `crates/modules/purchasing/**`, root `Cargo.toml`.

- [ ] **Step 1:** Schema step 1 (seven tables, statuses as `CHECK`s, supplier snapshot columns, item id + code/name/UOM snapshot on lines, `received_milli`/`billed_milli` derived — not stored), domain amount rules (same formulas as Sales), numbering, facade use cases: list/get/create/save/delete (drafts), `send_order`, `cancel_order`, `receipt_from_order`, `receive`, `void_receipt`, `bill_from_order`, `post_bill`, `void_bill`, `record_payment`, `void_payment`, `order_progress`, bill payment status (with `today`), auto-Close, `supplier_references(id) -> u32`, `item_references(id) -> u32`. `receive`/`void_receipt` return the per-line stock moves the composition root must apply (item id, qty, unit cost / value).
- [ ] **Step 2:** clippy clean; commit `feat(purchasing): purchasing module`.

### Task 3: Composition root, guards, bindings

**Files:** `src-tauri` (`Cargo.toml`, `db.rs`, `error.rs`, `ipc.rs`, `commands/mod.rs`, new `commands/purchasing.rs`, new `workflows/purchasing.rs`); partners deletion and inventory item deletion paths gain the guards (if the Sales stage already routes partners deletion through a workflow when you rebase, add the supplier check there); `errors.ts` en/id; `pnpm bindings`.

- [ ] **Step 1:** `receive` = purchasing facade + Inventory `receive_stock` per line in one transaction; `void_receipt` = purchasing facade + `return_received_stock` per line in one transaction (any refusal rolls everything back).
- [ ] **Step 2:** clippy clean, bindings, commit `feat(purchasing): commands, stock moves, guards and bindings`.

### Task 4: Pages and print

**Files:** `src/features/purchasing/**`, routes `purchase-orders`, `goods-receipts`, `bills`, `payments-made` → `index.tsx` + `$…Id.tsx`; `lib/i18n/{en,id}/purchasing.ts`. If `src/features/sales/` (document kit) is on master when you start this task, reuse its components instead of duplicating; otherwise build `src/features/purchasing/` self-contained with the same structure (the audit may unify them later).

- [ ] **Step 1:** Four list pages and four document pages per the spec; item picker on PO lines.
- [ ] **Step 2:** Purchase Order print layout (`window.print()`, print CSS hides the shell).
- [ ] **Step 3:** `vite build`, typecheck, lint clean; CDP scenario on scratch data covering every Review Focus line (create supplier and items via IPC; PO → partial GR → bill → payments → Closed; void paths; guards; Generate-consumed stock for the void refusal). Screenshots EN/ID, dark/light. Clean up scratch records.
- [ ] **Step 4:** Commit `feat(purchasing): orders, receipts, bills and payments pages`.

### Task 5: Docs and gate

- [ ] **Step 1:** README ERP paragraph (Purchasing flow, stock in from receipts, guards); ERP skeleton spec rows → Works.
- [ ] **Step 2:** `pnpm check` green; stop and report (the coordinating thread audits and merges).
