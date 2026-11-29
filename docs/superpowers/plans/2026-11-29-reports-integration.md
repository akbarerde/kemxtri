# Reports and Automatic Journal Entries Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every money-moving document posts its journal entry automatically, and the five ERP reports work.

**Architecture:** Modules gain small public read/return APIs (amounts in sen, movement ids and values); `src-tauri/src/workflows/ledger.rs` turns each document event into a Finance entry inside the action's transaction; `src-tauri/src/workflows/reports/` builds report DTOs from module read APIs; the frontend fills the five report routes.

**Tech Stack:** Rust (rusqlite, serde, specta), Tauri 2 + tauri-specta, React 19, TanStack Router/Query, `@workspace/ui`, `lib/i18n`.

**Spec:** `docs/superpowers/specs/2026-11-29-reports-integration-design.md` (+ the Sales, Purchasing, Finance and Inventory ERP specs for document rules)

## Global Constraints

- No test files, test crates, `#[cfg(test)]` or test tooling. Verify with `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --filter console typecheck`, `pnpm --filter console lint`, scratch scripts outside the repo, and the app over CDP on a scratch `KEMXTRI_DATA_DIR`.
- Never touch `%APPDATA%\KEMXTRI`; restore shared WebView localStorage keys you change (`kemxtri.language` is `en`).
- **No schema change in any module** (no new migration steps). Modules never read each other's tables.
- Money integer sen; DTO money as sen strings (Finance's `balanceSen` pattern) or the module's existing convention; no `i64`/`u64` in DTOs.
- An event's entry posts in the same transaction as the action (`unchecked_transaction` in the workflow; module savepoints inside); any posting error rolls the whole action back.
- Reversal date = `max(today local, entry date)`; posting date = the document's date (stock movements: today local). Local date: the command's `utcOffsetMinutes` when it has one, else `time::UtcOffset::current_local_offset()` falling back to UTC.
- Zero totals post nothing; reversing a source with no entry is a no-op (`Finance::has_source_entry`).
- EN + ID (`lib/i18n/{en,id}/reports.ts` + additions), `errors.ts` keys for new Rust messages; design tokens only; brand KEMXTRI; write `\` with the file tool or Python `chr(92)`.
- Gate: `pnpm check` at the repo root.

## Review Focus

- After PO 3 @ Rp10 −33,33% (receipt Rp20,00) → bill (Rp20,00 + PPN Rp2,20) → payment from Bank: 1-1400 +20,00, 2-1110 = 0, 1-1500 +2,20, 2-1100 = 0, Bank −22,20; voiding the payment, bill and receipt (in that order) returns every balance to 0.
- Generate on a Material with average cost Rp 1.500/sheet consuming 2 sheets → HPP +3.000, Persediaan −3.000; a Generate whose files fail returns the sheets and leaves both at their earlier balances.
- Stock report: after **Post the difference**, Persediaan (books) = Σ item stock value, and it stays equal after a manual Stock in, a Stock out, an opname with a loss, a receipt, its void and a Generate.
- P&L for the month = Revenue − HPP − expenses, and Balance Sheet as of today shows Assets = Liabilities + Equity ("Balanced") after all of the above plus an expense with PPN and a cash→bank transfer.
- A sales payment or payment made to a parent or non-cash account is refused; voiding a document finalized before this stage (no entry) still works.

---

### Task 1: Module read/return APIs

**Files:** `crates/modules/{finance,sales,purchasing,inventory}/src/**` (+ `lib.rs` exports).

**Interfaces (Produces):**

- Finance: `pub fn has_source_entry(&self, source: &str, source_id: &str) -> Result<bool, FinanceError>`; `pub fn entry_for_source(&self, source: &str, source_id: &str) -> Result<Option<EntrySummaryDto>, FinanceError>` (the original, not its reversal); `pub fn sources_balance(&self, account_id: &str, sources: &[&str], source_id_prefix: &str) -> Result<i64, FinanceError>` (Σ debit − credit of non-draft lines whose entry source ∈ sources and source_id starts with the prefix); `pub fn account_totals(&self, from: Option<&str>, to: &str) -> Result<Vec<AccountTotal>, FinanceError>` (`AccountTotal { account: AccountDto, debit_sen: i64, credit_sen: i64 }`, non-draft entries dated in range — same inclusion rule as balances); `pub fn postable_cash_account(&self, id: &str) -> Result<String, FinanceError>` (wraps `cash_account`). Make the existing posting API (`post_entry`, `reverse_source`, `account_for_role`, `PostingLine`) reachable from `src-tauri` if it isn't.
- Sales: `pub fn invoice_amounts(&self, id: &str) -> Result<InvoiceAmounts, SalesError>` (`{ number, date, customer_name, subtotal_sen, tax_sen, total_sen: i64 }`); `pub fn payment_posting(&self, id: &str) -> Result<PaymentPosting, SalesError>` (`{ number, date, invoice_number, customer_name, amount_sen }`); `record_payment` returns the new payment id (it may already). Report read: `pub fn invoice_report_rows(&self, from: &str, to: &str, as_of: &str) -> Result<Vec<InvoiceReportRow>, SalesError>` (number, date, due date, customer id/code/name, project snapshot, subtotal/tax/total/paid sen, status non-void only) and `pub fn open_invoices(&self, as_of: &str) -> Result<Vec<InvoiceReportRow>, SalesError>` (issued on/before `as_of`, outstanding as of `as_of` > 0).
- Purchasing: `pub fn bill_posting(&self, id: &str) -> Result<BillPosting, PurchasingError>` (`{ order_id, number, date, supplier_name, subtotal_sen, tax_sen, total_sen }`); `pub fn payment_posting(&self, id: &str) -> Result<PaymentMadePosting, PurchasingError>` (`{ number, date, bill_number, supplier_name, amount_sen }`); `pub fn receipt_posting(&self, id: &str) -> Result<ReceiptPosting, PurchasingError>` (`{ order_id, number, date, supplier_name }`); `pub fn order_status(&self, id: &str) -> Result<PurchaseStatus, PurchasingError>`; report reads `bill_report_rows(from, to)` with per-line item id/code/name, billed qty and net amount, and `open_bills(as_of)`.
- Inventory: `move_stock` returns `Moved { id: String, value: Money }`; `record_stock_movement` returns `Moved`-like public `MovementPosted { id: String, kind: MovementKindDto, value_sen: i64 }`; `SheetsTaken::movement_id(&self) -> &str` and `SheetsTaken::value_sen(&self) -> i64`; `post_opname` returns `OpnamePosted { number: String, net_value_sen: i64 }`; `pub fn stock_value_sen(&self) -> Result<i64, InventoryError>` (Σ item values); `pub fn movements_between(&self, from_ms: i64, to_ms: i64) -> Result<Vec<StockMovementDto>, InventoryError>`.

- [ ] **Step 1:** Implement the APIs above; keep existing callers compiling (Generate, stock workflow, commands).
- [ ] **Step 2:** clippy clean; commit `feat(erp): module read and posting APIs for the ledger`.

### Task 2: Ledger workflow (Part A)

**Files:** new `apps/native/console/src-tauri/src/workflows/ledger.rs`; modify `workflows/{sales,purchasing,generate,stock?}.rs`, `commands/{sales,purchasing,inventory,finance}.rs`, `ipc.rs`, `errors.ts` en/id; `pnpm bindings`.

**Interfaces:**

- Consumes: Task 1.
- Produces (commands): `sales_record_payment(invoice_id, input, account_id, utc_offset_minutes)` and `record_payment_made(bill_id, input, account_id, utc_offset_minutes)` gain `account_id: String`; new `finance_entry_for_source(source: String, source_id: String) -> Option<EntrySummaryDto>`; new `post_inventory_opening(utc_offset_minutes) -> Option<String>` (entry id, None when already equal).
- `ledger.rs` functions, each taking `conn: &Connection` (inside the caller's transaction): `invoice_issued`, `invoice_voided`, `payment_received(conn, payment_id, account_id)`, `payment_received_voided`, `receipt_received(conn, receipt_id, moves: &ReceiptStockMoves)`, `receipt_voided`, `bill_posted`, `bill_voided`, `close_residual(conn, order_id)`, `payment_made(conn, payment_id, account_id)`, `payment_made_voided`, `production(conn, taken: &SheetsTaken, memo)`, `production_returned(conn, taken)`, `stock_moved(conn, moved: &MovementPosted, memo)`, `opname_posted(conn, opname_id, posted: &OpnamePosted)`, `inventory_opening(conn, date) -> Option<String>`. Sources/ids/lines exactly per the spec table.

- [ ] **Step 1:** Write `ledger.rs`; call it from every action listed in the spec (Sales finalize Invoice, void invoice, record/void payment; Purchasing receive/void receipt, post/void bill, record/void payment, then `close_residual` after receipt and bill actions when the order is Closed; Generate inside its recording transaction and `return_sheets` path in its own transaction; manual stock movement; opname post). Sales/Purchasing void/record commands that today run outside a workflow transaction move into one.
- [ ] **Step 2:** Payment dialogs: cash/bank picker (Finance `listFinanceCashBankAccounts`, rows without children, default role `cash`); Sales and Purchasing payment pages and invoice/receipt/bill/opname/expense pages show "Journal entry JV-…" linking `/journal/$entryId` via `finance_entry_for_source`.
- [ ] **Step 3:** clippy, bindings, typecheck, lint; commit `feat(erp): automatic journal entries`.

### Task 3: Reports (Part B)

**Files:** new `src-tauri/src/workflows/reports/{mod,sales,purchasing,stock,financial}.rs`, `commands/reports.rs`; frontend `src/features/reports/**`, routes `reports/{sales,purchasing,stock,profit-loss,balance-sheet}.tsx` (replace the Soon pages; keep paths in `nav-erp.tsx` / `lib/sidebar-tabs.ts`), `lib/i18n/{en,id}/reports.ts`.

**Interfaces:**

- Commands: `sales_report(from, to, utc_offset_minutes)`, `purchasing_report(from, to, utc_offset_minutes)`, `stock_report(from, to, utc_offset_minutes)`, `profit_loss_report(from, to)`, `balance_sheet_report(as_of)`; dates `YYYY-MM-DD`, from ≤ to else `error.reports.invalidRange`.
- Aging buckets by days past due as of the range end: `notDue`, `d1to30`, `d31to60`, `d61to90`, `over90`.
- Balance sheet: sections assets/liabilities/equity with accounts (normal-balance sign; contra accounts negative within their section), `priorYearsProfitSen`, `currentYearProfitSen`, `totalAssetsSen`, `totalLiabilitiesEquitySen`, `balanced: bool`.

- [ ] **Step 1:** Backend builders + commands + bindings.
- [ ] **Step 2:** Five pages: range picker (default this month; Balance Sheet one date, default today), Print with Company header and print CSS (pattern of `features/sales/print`), empty states; Stock report reconciliation card with **Post the difference** (confirm dialog) calling `post_inventory_opening`.
- [ ] **Step 3:** `vite build`, typecheck, lint; CDP scenario on scratch data covering every Review Focus line (create partners/items via IPC, opening sync first, then the PO/bill/payment chain, a Generate on a scratch project with artwork + data, manual movements, an opname, an expense, a transfer; compare report numbers with the Chart of Accounts balances); screenshots EN/ID dark/light of each report and one print PDF; clean up; commit `feat(erp): reports`.

### Task 4: Docs and gate

- [ ] **Step 1:** README ERP paragraph (automatic entries, which accounts, opening sync, reports); ERP skeleton spec: Reports rows → Works, stage 6 done.
- [ ] **Step 2:** `pnpm check` green; stop and report in Indonesian with the head commit (the coordinating thread audits and merges).
