# ERP: module map and stages

Date: 2026-11-28 · Status: skeleton built (every page below exists; only
Inventory works, the rest say "Soon")

## Intent

The user wants a complete ERP for the wristband print shop inside KEMXTRI
Console, built in stages. Stage 0 is this skeleton: the whole ERP is
visible in the ERP tab, page by page, so each later stage fills in pages
that already have a place. The user said "Lanjutkan" to the draft map
below instead of answering the scoping question (how the business keeps
its books today), so the map and the stage order are proposals to revisit
at the start of each stage.

## Module map (ERP tab)

Each module is a menu that opens to its pages (it opens by itself when you
arrive on one of them; collapsed to icons, it links to its first page).
Source of truth: `apps/native/console/src/components/nav-erp.tsx`; every
top-level path is also listed for the ERP tab in `src/lib/sidebar-tabs.ts`.

| Module     | Page              | Path                            | State |
| ---------- | ----------------- | ------------------------------- | ----- |
| Sales      | Customers         | `/customers`                    | Soon  |
|            | Quotations        | `/quotations`                   | Soon  |
|            | Sales Orders      | `/sales-orders`                 | Soon  |
|            | Delivery Orders   | `/delivery-orders`              | Soon  |
|            | Invoices          | `/invoices`                     | Soon  |
|            | Payments Received | `/payments-received`            | Soon  |
| Purchasing | Suppliers         | `/suppliers`                    | Soon  |
|            | Purchase Orders   | `/purchase-orders`              | Soon  |
|            | Goods Receipts    | `/goods-receipts`               | Soon  |
|            | Bills             | `/bills`                        | Soon  |
|            | Payments Made     | `/payments-made`                | Soon  |
| Inventory  | Items             | `/inventory`                    | Works |
|            | Categories        | `/inventory?section=categories` | Works |
|            | Stock history     | `/inventory?section=history`    | Works |
|            | Stock Opname      | `/stock-opname`                 | Works |
| Finance    | Cash & Bank       | `/cash-bank`                    | Soon  |
|            | Expenses          | `/expenses`                     | Soon  |
|            | Chart of Accounts | `/accounts`                     | Soon  |
|            | Journal           | `/journal`                      | Soon  |
| Reports    | Sales Report      | `/reports/sales`                | Soon  |
|            | Purchasing Report | `/reports/purchasing`           | Soon  |
|            | Stock Report      | `/reports/stock`                | Soon  |
|            | Profit & Loss     | `/reports/profit-loss`          | Soon  |
|            | Balance Sheet     | `/reports/balance-sheet`        | Soon  |

Labels are plural in English (Customers, Invoices, …); Indonesian names
are in `lib/i18n/id/shell.ts` (Pelanggan, Penawaran, Pesanan Penjualan,
Surat Jalan, Faktur, Penerimaan Pembayaran, Pemasok, Pesanan Pembelian,
Penerimaan Barang, Tagihan Pemasok, Pembayaran ke Pemasok, Stok Opname,
Kas & Bank, Biaya, Bagan Akun, Jurnal, Laporan …, Laba Rugi, Neraca).

## Proposed stages (to confirm one by one)

1. **Master data:** Customers and Suppliers (everything else refers to
   them).
2. **Sales:** Quotations → Sales Orders → Delivery Orders → Invoices →
   Payments Received; decide how a Sales Order relates to a Studio project.
3. **Purchasing:** Purchase Orders → Goods Receipts (stock in) → Bills →
   Payments Made.
4. **Inventory:** stock movements from Goods Receipts and Generate, Stock
   Opname.
5. **Finance:** Cash & Bank, Expenses; then decide how deep to go (Chart of
   Accounts and Journal mean full double-entry bookkeeping).
6. **Reports:** built last, from the data the stages above record.

Each stage gets its own brainstorm, spec and plan before any code.

## Open questions (for the stage they belong to)

- How the business keeps its books today, and what hurts most (order of
  stages).
- How deep Finance goes: operational (receivables, payables, cash) or full
  accounting (journal, balance sheet, PPN/tax).
- Whether an accepted Quotation or Sales Order creates a Studio project.
