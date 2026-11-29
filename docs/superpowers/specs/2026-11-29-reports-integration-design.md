# Reports and automatic journal entries — design

Date: 2026-11-29 · Stage 6 of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)
· Written against master `095b318` (Sales, Purchasing and Finance core
merged). The user asked for the plan directly; the details are my calls
unless marked as the user's.

## Intent

Close the loop: every money-moving document posts to the books by itself,
and the five reports read finished data.

## Goals

1. Every event below posts one journal entry in the **same transaction**
   as the document action; a posting failure rolls the action back.
2. **Persediaan (1-1400) always equals Inventory's stock value** once the
   opening is synced (every value change of stock posts).
3. Five reports with a date range, EN/ID, print / save as PDF.

## Non-goals

Period closing, budgets, cash-flow statement, tax reports (e-Faktur/SPT),
backfilling entries for documents finalized before this stage (the stock
opening sync covers inventory; older sales/purchasing documents simply
have no entry).

## Part A — Automatic journal entries

Posted through `Finance::post_entry(source, source_id, date, memo, lines)`
and reversed through `Finance::reverse_source(source, source_id, date)`
from `src-tauri/src/workflows/ledger.rs`, accounts by role. Dates: the
document's date when posting; a reversal is dated
`max(today, entry date)`. Memo: the document number (and party name).

| Event                                              | source              | source_id                    | Entry                                                                                     |
| -------------------------------------------------- | ------------------- | ---------------------------- | ----------------------------------------------------------------------------------------- |
| Sales invoice Issued                               | `sales_invoice`     | invoice id                   | Dr Piutang Usaha (total) / Cr Penjualan (subtotal) + Cr PPN Keluaran (tax, if > 0)        |
| Sales invoice Void                                 | —                   | —                            | reversal                                                                                  |
| Payment Received                                   | `sales_payment`     | payment id                   | Dr the cash/bank account chosen on the payment / Cr Piutang Usaha                         |
| Payment Received Void                              | —                   | —                            | reversal                                                                                  |
| Goods Receipt Received                             | `goods_receipt`     | `<order id>:<receipt id>`    | Dr Persediaan / Cr 2-1110 Utang Pembelian Belum Ditagih, Σ the receipt's stock values     |
| Goods Receipt Void                                 | —                   | —                            | reversal                                                                                  |
| Bill Posted                                        | `purchase_bill`     | `<order id>:<bill id>`       | Dr 2-1110 (subtotal) + Dr PPN Masukan (tax, if > 0) / Cr Utang Usaha (total)              |
| Bill Void                                          | —                   | —                            | reversal                                                                                  |
| Purchase order reaches Closed with 2-1110 residual | `purchase_close`    | `<order id>:close:<unix ms>` | the PO's 2-1110 residual (sen rounding between receipts and bills) against HPP            |
| Payment Made                                       | `purchase_payment`  | payment id                   | Dr Utang Usaha / Cr the cash/bank account chosen on the payment                           |
| Payment Made Void                                  | —                   | —                            | reversal                                                                                  |
| Production (Generate consumes sheets)              | `production`        | the movement id              | Dr Harga Pokok Penjualan / Cr Persediaan at the movement's value                          |
| Sheets returned (Generate files failed)            | —                   | —                            | reversal of that production entry                                                         |
| Manual Stock in / Stock out (Inventory page)       | `stock_movement`    | the movement id              | Stock in: Dr Persediaan / Cr 3-9000 Ekuitas Saldo Awal; Stock out: Dr HPP / Cr Persediaan |
| Stock Opname posted                                | `stock_opname`      | opname id                    | net value difference: Dr/Cr Persediaan against Harga Pokok Penjualan                      |
| Inventory opening sync (Stock report)              | `inventory_opening` | `<unix ms>`                  | Dr/Cr Persediaan against 3-9000 Ekuitas Saldo Awal for (stock value − Persediaan balance) |

Rules:

- Zero-value events post nothing (an entry needs a total > 0); a void of
  a document that has no entry (finalized before this stage, or zero
  value) reverses nothing.
- **Stock adjustments go to Harga Pokok Penjualan** (role `cogs`): opname
  differences, manual Stock out and the GR/IR residual. Small shops book
  shrinkage as cost of goods; it needs no new account or role (the role
  `CHECK` can't change without rebuilding `finance_accounts`). **Manual
  Stock in** is initial or found stock (purchases go through Purchasing),
  so it enters against Ekuitas Saldo Awal, never as income (changed
  2026-11-30: crediting HPP inflated profit).
- **COGS is recognised at production** (Generate), when the sheets leave
  stock — the shop prints to order; deliveries post nothing.
- **GR/IR (user decision 2026-11-29):** receipts accrue 2-1110, bills clear
  it. Receipt values and bill subtotals both come from `line.amount(qty)`,
  so they match when bills follow receipts; whenever an order is Closed
  after a receipt or bill action, the composition root posts the PO's
  remaining 2-1110 balance (Σ of its `goods_receipt`, `purchase_bill`,
  `purchase_close` entries, by source-id prefix `<order id>:`) against
  HPP, so a closed PO leaves 2-1110 at exactly zero. A reopened PO needs
  nothing reversed: the next close posts the new residual.
- **Payments choose their account:** the Payment Received and Payment
  Made dialogs gain a cash/bank account picker (postable `cash_bank`
  accounts, default 1-1100 Kas); it is stored only on the journal entry
  (no Sales/Purchasing schema change) and shown on the payment page.
- Documents show their entry: invoice, payment, receipt, bill, payment
  made, opname and expense pages link "Journal entry JV-…" when one
  exists.
- **Opening sync:** data from before this stage has stock without
  entries. The Stock report shows _Stock value_ vs _Persediaan (books)_;
  when they differ, **Post the difference** posts the `inventory_opening`
  entry. Afterwards they stay equal by Goal 2.

## Part B — Reports

Routes `/reports/sales`, `/reports/purchasing`, `/reports/stock`,
`/reports/profit-loss`, `/reports/balance-sheet` (replacing the Soon
pages). Date range (default this month; Balance Sheet takes one "as of"
date, default today), Print (A4, `window.print()`, print CSS hides the
shell, header from Settings → Company), EN/ID, amounts in rupiah with
`formatMoney`.

- **Sales Report:** Issued (non-void) invoices dated in the range — totals
  (count, subtotal, tax, total, paid, outstanding); by customer; by
  project (orders' project snapshot; "No project"); open receivables as
  of the range end with aging by days past due: Not yet due, 1–30, 31–60,
  61–90, > 90.
- **Purchasing Report:** Posted (non-void) bills dated in the range —
  totals; by supplier; by item (billed quantity and net amount per item);
  open payables as of the range end with the same aging buckets.
- **Stock Report:** per item: on hand, reserved, available, average cost,
  value (now); movements dated in the range by kind (in, out, production,
  opname) with quantity and value; low-stock list (available ≤ min stock);
  the books reconciliation and opening sync above.
- **Profit & Loss:** for the range, from journal lines of non-draft
  entries (reversals included, the same rule as account balances):
  Revenue (revenue accounts), Cost of goods sold (role `cogs`), Gross
  profit, Expenses (other expense accounts, by account), Net profit.
- **Balance Sheet:** as of a date: Assets, Liabilities, Equity by account
  (contra accounts reduce their section), plus _Retained earnings from
  prior years_ (net profit of all entries before 1 January of that year,
  added to 3-3000) and _Current year profit_ (1 January → date). Shows
  Assets = Liabilities + Equity and states "Balanced" or the difference.

## Module boundaries

Modules stay independent; `src-tauri/src/workflows/ledger.rs` maps events
to entries, `src-tauri/src/workflows/reports/*.rs` assemble the reports
from public read APIs each module adds (sales invoices with amounts in
sen, purchasing bills and lines, inventory movements in a date range,
finance account totals in a range). Report DTOs live in `src-tauri`.

## Constraints

No test files; scratch data only; applied migrations never change (this
stage needs **no schema change**); no `i64`/`u64` in DTOs (money as sen
strings, as Finance does); EN + ID; design tokens; brand KEMXTRI.

## Left to the builder

Layouts, chart or no chart, extra columns, file split.
