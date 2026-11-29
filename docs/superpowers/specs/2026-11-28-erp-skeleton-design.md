# ERP: module map and stages

Date: 2026-11-28 · Status: Stages 0–6 complete.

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
| Sales      | Customers         | `/customers`                    | Works |
|            | Quotations        | `/quotations`                   | Works |
|            | Sales Orders      | `/sales-orders`                 | Works |
|            | Delivery Orders   | `/delivery-orders`              | Works |
|            | Invoices          | `/invoices`                     | Works |
|            | Payments Received | `/payments-received`            | Works |
| Purchasing | Suppliers         | `/suppliers`                    | Works |
|            | Purchase Orders   | `/purchase-orders`              | Works |
|            | Goods Receipts    | `/goods-receipts`               | Works |
|            | Bills             | `/bills`                        | Works |
|            | Payments Made     | `/payments-made`                | Works |
| Inventory  | Items             | `/inventory`                    | Works |
|            | Categories        | `/inventory?section=categories` | Works |
|            | Stock history     | `/inventory?section=history`    | Works |
|            | Stock Opname      | `/stock-opname`                 | Works |
| Finance    | Cash & Bank       | `/cash-bank`                    | Works |
|            | Expenses          | `/expenses`                     | Works |
|            | Chart of Accounts | `/accounts`                     | Works |
|            | Journal           | `/journal`                      | Works |
| Reports    | Sales Report      | `/reports/sales`                | Works |
|            | Purchasing Report | `/reports/purchasing`           | Works |
|            | Stock Report      | `/reports/stock`                | Works |
|            | Profit & Loss     | `/reports/profit-loss`          | Works |
|            | Balance Sheet     | `/reports/balance-sheet`        | Works |

Labels are plural in English (Customers, Invoices, …); Indonesian names
are in `lib/i18n/id/shell.ts` (Pelanggan, Penawaran, Pesanan Penjualan,
Surat Jalan, Faktur, Penerimaan Pembayaran, Pemasok, Pesanan Pembelian,
Penerimaan Barang, Tagihan Pemasok, Pembayaran ke Pemasok, Stok Opname,
Kas & Bank, Biaya, Bagan Akun, Jurnal, Laporan …, Laba Rugi, Neraca).

## Proposed stages (to confirm one by one)

1. **Master data:** Customers and Suppliers (everything else refers to
   them).
2. **Sales (done):** Quotations → Sales Orders → Delivery Orders → Invoices →
   Payments Received. Sales orders can reference existing Studio projects
   and wristbands. [Sales design](2026-11-29-sales-design.md)
3. **Purchasing:** Purchase Orders → Goods Receipts (stock in) → Bills →
   Payments Made.
4. **Inventory:** stock movements from Goods Receipts and Generate, Stock
   Opname.
5. **Finance:** double-entry bookkeeping with Chart of Accounts, Journal,
   Cash & Bank, and Expenses.
6. **Reports and automatic journal entries (complete).** Money-moving
   documents post to Finance, and the five reports read the recorded data.

Each stage gets its own brainstorm, spec and plan before any code.

## Open questions (for the stage they belong to)

- How the business keeps its books today, and what hurts most (order of
  stages).
