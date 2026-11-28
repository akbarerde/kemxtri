# Finance (core) — design

Date: 2026-11-29 · Stage 5 of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)

## Intent

The books of the shop. The approved ERP map has Chart of Accounts, Journal
and a Balance Sheet, which only double-entry bookkeeping can give, so
Finance is **double-entry**, sized for a small Indonesian business. This
stage builds the core that stands on its own; automatic entries from Sales,
Purchasing and Inventory come with stage 6 (they need those modules on
master first). The user asked for the plan directly; the details are my
calls.

## Goals

1. **Chart of Accounts** seeded with a standard Indonesian SME chart,
   editable, with live balances.
2. **Journal**: balanced manual entries, posted entries immutable,
   reversal instead of edits.
3. **Cash & Bank**: cash and bank accounts, opening balances, transfers,
   statements with running balance.
4. **Expenses**: record an expense paid from a cash/bank account (optional
   PPN Masukan, optional supplier) → its journal entry.
5. A posting API other modules' workflows will call in stage 6.

## Non-goals

Automatic entries from sales/purchasing/inventory (stage 6), financial
reports (stage 6), period closing/locking, budgets, multi-currency, fixed
asset register and depreciation schedules, bank reconciliation, tax
filing/e-Faktur.

## Anti-goals

- An unbalanced entry or a posted entry that changes.
- Deleting an account that has postings.
- Balances computed differently on two pages.

## Chart of Accounts

Account: code (1–20, unique ignoring case), name (1–80), type
(`asset`, `liability`, `equity`, `revenue`, `expense`; normal balance debit
for asset/expense, credit for the others), optional parent (one level),
`cash_bank` flag (asset accounts only), active flag, optional **role**
(system accounts later integrations post to; one account per role).

Seeded on migration, with Indonesian names (account names are the shop's
data and are shown as stored in both UI languages):

| Code   | Name                          | Type                          | Role / flag              |
| ------ | ----------------------------- | ----------------------------- | ------------------------ |
| 1-1100 | Kas                           | asset                         | cash_bank, role `cash`   |
| 1-1200 | Bank                          | asset                         | cash_bank, role `bank`   |
| 1-1300 | Piutang Usaha                 | asset                         | role `receivable`        |
| 1-1400 | Persediaan                    | asset                         | role `inventory`         |
| 1-1500 | PPN Masukan                   | asset                         | role `vat_in`            |
| 1-1600 | Uang Muka Pembelian           | asset                         |                          |
| 1-2100 | Aset Tetap                    | asset                         |                          |
| 1-2200 | Akumulasi Penyusutan          | asset (contra, normal credit) |                          |
| 2-1100 | Utang Usaha                   | liability                     | role `payable`           |
| 2-1110 | Utang Pembelian Belum Ditagih | liability                     | role `unbilled_payable`  |
| 2-1200 | PPN Keluaran                  | liability                     | role `vat_out`           |
| 2-1300 | Utang Lain-lain               | liability                     |                          |
| 3-1000 | Modal Pemilik                 | equity                        | role `owner_equity`      |
| 3-2000 | Prive                         | equity (normal debit)         |                          |
| 3-3000 | Laba Ditahan                  | equity                        | role `retained_earnings` |
| 3-9000 | Ekuitas Saldo Awal            | equity                        | role `opening_balance`   |
| 4-1000 | Penjualan                     | revenue                       | role `sales`             |
| 4-9000 | Pendapatan Lain-lain          | revenue                       |                          |
| 5-1000 | Harga Pokok Penjualan         | expense                       | role `cogs`              |
| 6-1100 | Beban Gaji                    | expense                       |                          |
| 6-1200 | Beban Sewa                    | expense                       |                          |
| 6-1300 | Beban Listrik, Air & Internet | expense                       |                          |
| 6-1400 | Beban Transportasi            | expense                       |                          |
| 6-1500 | Beban Perlengkapan            | expense                       |                          |
| 6-1600 | Beban Pemeliharaan            | expense                       |                          |
| 6-1700 | Beban Penyusutan              | expense                       |                          |
| 6-1900 | Beban Lain-lain               | expense                       |                          |
| 7-1000 | Beban Administrasi Bank       | expense                       |                          |

So the account carries an explicit `normal_balance` (`debit`/`credit`),
defaulting from its type, editable for contra accounts. An account with
postings or children, or with a role, can't be deleted (it can be made
inactive unless it has a role); its type can't change once it has
postings.

## Journal

Entry: number `JV-YYYY-NNNN` (local year, never reused), date
`YYYY-MM-DD`, memo (0–200), source (`manual`, `opening`, `transfer`,
`expense`; stage 6 adds `sales_invoice`, `sales_payment`, `purchase_bill`,
`purchase_payment`, `goods_receipt`, `production`, …) with `source_id`,
status Draft → Posted; Reversed (a posted entry whose reversal exists).
Lines: account (active, not a parent with children), debit or credit in
sen (exactly one > 0), memo (0–120). **Post** requires ≥ 2 lines and Σ
debit = Σ credit > 0. Posted entries are immutable; **Reverse** creates a
Posted entry on a chosen date with debits and credits swapped, memo
"Reversal of JV-…", and marks the original Reversed. Only manual drafts
are edited/deleted by hand; entries from other sources are created and
reversed by their documents.

Balances: Σ(debit − credit) of Posted lines (reversals included), shown
in the account's normal-balance sign.

## Cash & Bank

- Lists every active `cash_bank` account with its balance; **Add bank
  account** creates a child of 1-1200 (code `1-12NN`, name e.g. "Bank
  BCA 123…") with `cash_bank`.
- **Opening balance** per cash/bank account (once, or replaced while its
  entry is the only `opening` entry for that account): entry against
  3-9000 Ekuitas Saldo Awal.
- **Transfer** `TRF-YYYY-NNNN`: from/to account (different cash/bank),
  date, amount, memo → Posted entry; Void = reverse.
- **Statement**: an account's posted lines by date with running balance,
  date range filter.

## Expenses

`EXP-YYYY-NNNN`: date, expense account (type expense, active), paid from
(cash/bank account), amount before tax (Rp, 2 decimals), PPN Masukan
(off/on, rate bp default 1100 → tax half-up on amount; debit 1-1500),
optional supplier (an active supplier, snapshotted by the composition
root), reference 0–60, notes 0–500. Draft → Posted (entry: Dr expense
[+ Dr PPN Masukan], Cr cash/bank) → Void (reverses the entry).

## Posting API (for stage 6)

`Finance::post_entry(source, source_id, date, memo, lines) -> entry id`
(validated and Posted in the caller's transaction),
`Finance::reverse_source(source, source_id, date)`, and
`Finance::account_for_role(role) -> account id`.

## Module and pages

- New crate `crates/modules/finance` (`kemxtri-finance`, module `finance`):
  `finance_accounts`, `finance_entries`, `finance_entry_lines`,
  `finance_transfers`, `finance_expenses`. Money integer sen. Supplier
  checks for expenses in `src-tauri/src/workflows/finance.rs`; the
  partners deletion guard refuses suppliers used by expenses
  (`error.finance.supplierInUse`; Sales/Purchasing add their own checks on
  the same path).
- Pages: `/accounts` (tree by type with balances, add/edit/deactivate),
  `/journal` (list with filters, entry page with lines editor and live
  balance check, Post, Reverse), `/cash-bank` (accounts with balances,
  opening balance, transfer dialog, statement page
  `/cash-bank/$accountId`), `/expenses` (list + document page, Post, Void).

## Constraints

No test files; scratch data only; applied migrations never change
(`finance` starts at step 1, which seeds the chart); no `i64`/`u64` in
DTOs; EN + ID UI (account names are data and stay as stored); design
tokens; brand KEMXTRI.

## Left to the builder

Layouts, extra columns, the account tree's look, file split.
