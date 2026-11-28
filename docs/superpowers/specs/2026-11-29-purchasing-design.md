# Purchasing — design

Date: 2026-11-29 · Stage 3 of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)
(stock receipts close the open part of stage 4) · Mirrors
[2026-11-29-sales-design.md](2026-11-29-sales-design.md) on the supplier side.

## Intent

What the shop buys — sheets of Art Paper, LMO, Tyvek®, ink, packaging —
ordered from suppliers, received into Inventory at its cost, billed and
paid. The user asked for the plan directly; every detail is my call,
chosen to mirror Sales so both sides read the same.

## Goals

1. Purchase Orders, Goods Receipts, Bills and Payments Made pages work.
2. A Goods Receipt puts stock **in** to Inventory at the order's net unit
   cost (moving average updates), referenced by the receipt number.
3. Bills track what is owed to suppliers, with due dates and payment status.
4. A Purchase Order can be printed to send to the supplier.

## Non-goals

Purchase returns, debit notes, landed costs (freight spread over items),
multi-currency, requisitions/approvals, supplier price lists, journal
entries (Finance integration, stage 6), reports.

## Anti-goals

- Stock that doesn't match receipts: every Received GR line is exactly one
  Inventory `in` movement; voiding a GR takes exactly that stock back out.
- Issued or paid documents that silently change (Void + new document).
- A supplier deleted while documents refer to it.

## Documents and flow

| Document       | Number           | Statuses                                                                             | Made from             |
| -------------- | ---------------- | ------------------------------------------------------------------------------------ | --------------------- |
| Purchase Order | `PO-YYYY-NNNN`   | Draft → Sent → Closed; Cancelled                                                     | new                   |
| Goods Receipt  | `GR-YYYY-NNNN`   | Draft → Received; Void                                                               | a Sent purchase order |
| Bill           | `BILL-YYYY-NNNN` | Draft → Posted; Void; payment status Unpaid / Partly paid / Paid / Overdue (derived) | a Sent purchase order |
| Payment Made   | `PAY-YYYY-NNNN`  | Recorded; Void                                                                       | a Posted bill         |

Shared rules exactly as in Sales: numbering per type and local year, never
reused; date `YYYY-MM-DD` editable while Draft; an **active supplier**
snapshotted when leaving Draft; notes 0–500; only drafts edit/delete;
issued documents read-only; Void/Cancel keep the document.

- **Purchase Order lines:** an **Inventory item** (required — purchasing
  buys stock), description (prefilled `<code> · <name>`, editable 1–160),
  quantity in the item's UOM (decimals only for m/l/kg, as Inventory),
  unit price (Rp ≥ 0, 2 decimals), discount %. PPN per document off or on
  (rate bp, default 1100). Expected date (optional). **Closed**
  automatically when every line is fully received and fully billed;
  **Cancel** only while nothing is received or billed.
- **Goods Receipt:** from a Sent PO; lines default to unreceived quantity
  (editable down, never above). **Receive** records, per line, an
  Inventory `in` movement: quantity, **net unit cost** = line amount ÷
  quantity (after discount, **excluding PPN**), reference = GR number,
  `ref_kind = "goods_receipt"`, `ref_id` = GR id. **Void** takes each line
  back out of stock at the value it came in with; refused (`error.
purchasing.stockUsed`) when the item's on hand is now lower than the
  quantity to take back.
- **Bill:** from a Sent PO; supplier invoice number (0–60, required to
  Post), lines default to received-not-yet-billed quantities (editable,
  never above ordered − billed). Due date = bill date + supplier payment
  terms. Post → counts. Void only without (non-void) payments.
- **Payment Made:** for one Posted bill: date, amount (0 < amount ≤
  outstanding), method (`cash`, `transfer`, `other`), reference 0–60.

Amounts: identical rules to Sales (integer sen, line amount half-up with
discount bp, PPN on subtotal, total = subtotal + tax). Quantities are
Inventory quantities (integer thousandths in storage, `f64` units in DTOs).

## Inventory interface (new, in `kemxtri-inventory`)

- `receive_stock(item_id, qty_milli, unit_cost_sen, reference, ref_id)` →
  an `in` movement with `ref_kind = "goods_receipt"`, priced at cost.
- `return_received_stock(item_id, qty_milli, value_sen, reference,
ref_id)` → an `out` movement of exactly that value; refused if on hand <
  qty.
- Both refuse unknown items; they run inside the caller's transaction
  (savepoint).

## Module and boundaries

New crate `crates/modules/purchasing` (`kemxtri-purchasing`, module
`purchasing`): `purchasing_orders`, `purchasing_order_lines`,
`purchasing_receipts`, `purchasing_receipt_lines`, `purchasing_bills`,
`purchasing_bill_lines`, `purchasing_payments`. It stores supplier and
item ids **with snapshots**; cross-module work (active supplier check,
item lookup, stock in/out) lives in `src-tauri/src/workflows/purchasing.rs`.

- **Supplier deletion guard:** partners deletion goes through the
  composition root, which refuses (`error.purchasing.supplierInUse` with
  the count) when any purchasing document refers to the supplier. (The
  Sales stage adds the customer guard on the same path; keep both.)
- **Item deletion guard:** deleting an Inventory item referenced by any
  purchasing document is refused (`error.purchasing.itemInUse`).

## Pages

`/purchase-orders`, `/goods-receipts`, `/bills`, `/payments-made`: list +
`$id` document page, same structure as the Sales pages (views by status,
filter by number/supplier, related-documents panel, read-only when not
Draft). PO lines pick an Inventory item (search by code/name; shows UOM).
**Print** on the Purchase Order page (A4, company header from the
Company details — read them through whatever the Sales stage provides if
it is on master when you rebase; otherwise print with the name "KEMXTRI
Console" only and leave a note in your report).

## Constraints

No test files; scratch data only; applied migrations never change
(`purchasing` starts at step 1; Inventory gets no schema change); no
`i64`/`u64` in DTOs; EN + ID; design tokens; brand KEMXTRI.

## Left to the builder

Layout, extra columns, print typography, file split.
