# Sales — design

Date: 2026-11-29 · Stage 2 of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)
· Builds on [2026-11-29-customers-suppliers-design.md](2026-11-29-customers-suppliers-design.md)

## Intent

The sales side of the ERP: Quotations → Sales Orders → Delivery Orders →
Invoices → Payments Received, for the customers of stage 1. **Decided by
the user (option B):** Studio keeps its flow; a Sales Order _refers to_ an
existing Studio project and its wristbands, it never creates or changes
them. Everything else below is my call (the user asked for the plan
directly), chosen for a small Indonesian print shop.

## Goals

1. The five Sales pages work (they are "Soon" today).
2. Each document is numbered, dated, tied to an active customer, and moves
   through clear statuses; later documents are made _from_ earlier ones.
3. Amounts are exact (integer sen) and the PPN choice is explicit.
4. Quotations, Delivery Orders and Invoices can be printed (or saved as PDF
   by the system print dialog) with the shop's details.

## Non-goals

- Selling Inventory items or moving stock from a Delivery Order (wristband
  material already leaves stock at Generate).
- Credit notes, returns, multi-currency, price lists, e-Faktur export,
  journal entries (Finance stage), reports (Reports stage).
- Creating or editing Studio projects from Sales (option A, later).
- One payment spread over several invoices.

## Anti-goals

- A printed or paid document that silently changes: issued documents are
  read-only; corrections go through Void/Cancel and a new document.
- Totals that differ between screen, print and stored data.
- A customer that can be deleted while documents refer to it.

## Documents and flow

| Document         | Number          | Statuses                                                                             | Made from                     |
| ---------------- | --------------- | ------------------------------------------------------------------------------------ | ----------------------------- |
| Quotation        | `QUO-YYYY-NNNN` | Draft → Sent → Accepted / Rejected                                                   | new                           |
| Sales Order      | `SO-YYYY-NNNN`  | Draft → Confirmed → Closed; Cancelled                                                | an Accepted quotation, or new |
| Delivery Order   | `DO-YYYY-NNNN`  | Draft → Delivered; Void                                                              | a Confirmed sales order       |
| Invoice          | `INV-YYYY-NNNN` | Draft → Issued; Void; payment status Unpaid / Partly paid / Paid / Overdue (derived) | a Confirmed sales order       |
| Payment Received | `RCV-YYYY-NNNN` | Recorded; Void                                                                       | an Issued invoice             |

- Numbers per document type and local calendar year (UTC offset from the
  UI, as Stock Opname does); a number is assigned at creation and never
  reused, also after deletion of a draft.
- Every document has a **date** (local `YYYY-MM-DD`, editable while draft),
  a **customer** (an _active_ customer; name, code, address, city, tax ID
  snapshotted when the document leaves Draft) and **notes** (0–500).
- Only drafts can be edited or deleted. Leaving Draft is explicit (Send /
  Confirm / Deliver / Issue). Void/Cancel keeps the document, read-only,
  with its status.
- **Quotation:** valid-until date (default date + 14 days). Accept → button
  "Create Sales Order" copies customer, lines, PPN choice and links back
  (`quotation_id`). A quotation can make at most one order.
- **Sales Order:** optional **Studio project** (an existing project; name
  snapshotted). Each line may link one **wristband of that project**:
  picking it prefills description `<wristband> · <material>` and quantity
  from the wristband (both editable). Delivered and invoiced quantities per
  line are derived from Delivered DOs and Issued invoices. **Closed**
  automatically when every line is fully delivered _and_ fully invoiced;
  **Cancel** only while nothing is delivered or invoiced.
- **Delivery Order:** made from a Confirmed order; lines default to each
  order line's undelivered quantity (editable down to 0, never above);
  lines at 0 are dropped. Delivered → counts. Void is always allowed
  (invoices refer to the order, not to deliveries); the order's delivered
  quantity drops back.
- **Invoice:** made from a Confirmed order; lines default to _delivered but
  not yet invoiced_ quantities (editable, never above ordered − invoiced,
  so invoicing before delivery is possible by typing it). Due date =
  invoice date + customer payment terms (editable while draft). Issued →
  counts; Void allowed only without (non-void) payments.
- **Payment Received:** for one Issued invoice: date, amount (0 < amount ≤
  outstanding), method (`cash`, `transfer`, `other`), reference (0–60, e.g.
  a transfer number). Payment status of the invoice: Paid when payments =
  total, Partly paid when > 0, Overdue when unpaid/partly paid and today >
  due date, else Unpaid.

## Lines and amounts

- A line: description (1–160), quantity (whole pcs, 1–1,000,000), unit
  price (Rp, ≥ 0, up to 2 decimals), discount % (0–100, up to 2 decimals).
- Money is integer **sen**. Line amount = round_half_up(qty × price_sen ×
  (10000 − discount_bp) / 10000). Subtotal = Σ line amounts.
- **PPN** per document: off (default) or on at a rate in basis points
  (default 1100 = 11%, editable 0–10000). Tax = round_half_up(subtotal ×
  rate / 10000). Total = subtotal + tax. Documents made from another copy
  its PPN choice.
- Quantities and amounts are computed in Rust; the UI shows what the
  backend returns and previews the same formula while typing.

## Company details (for print)

A single "Company" record in the sales module (name, address, phone,
email, tax ID/NPWP, bank details (multi-line), invoice footer note), edited
in **Settings → Company**. Printing works with it empty (header shows
"KEMXTRI Console" only).

## Printing

Quotation, Delivery Order and Invoice pages have **Print**, which opens a
print layout (A4 portrait, company header, customer block, number/dates,
lines, totals, PPN line when on, notes, footer; Invoice adds bank details,
due date and payment status; Delivery Order shows quantities only and
signature boxes) via `window.print()`; the shell is hidden by print CSS.

## Module and boundaries

- New crate `crates/modules/sales` (`kemxtri-sales`, module `sales`):
  tables `sales_quotations`, `sales_quotation_lines`, `sales_orders`,
  `sales_order_lines`, `sales_deliveries`, `sales_delivery_lines`,
  `sales_invoices`, `sales_invoice_lines`, `sales_payments`,
  `sales_company`; no portable tables (documents belong to the PC).
- The crate stores customer/project/wristband **ids and snapshots**; it
  never reads `partners_*` or `projects_*`. The composition root
  (`src-tauri/src/workflows/sales.rs`) checks that a customer exists, is a
  customer and is active, and that a project/wristband exists (and the
  wristband belongs to the project), then passes snapshots in.
- **Customer deletion guard:** deleting partners goes through the
  composition root, which refuses (Conflict, `error.sales.customerInUse`
  with the count) when any sales document refers to the customer.
  Deactivating stays allowed. Deleting a Studio project or wristband stays
  allowed: orders keep their snapshot and show "(deleted)".

## Pages

- List pages (`/quotations`, `/sales-orders`, `/delivery-orders`,
  `/invoices`, `/payments-received`): table with Number, Date, Customer,
  (Project for orders), Total / Amount, Status badges, views by status,
  filter (number, customer, project), **New …** where allowed, row link to
  the document.
- Document page (`/<list>/$id`): header (number, status, actions), customer
  picker (active customers, search by code/name), dates, project picker
  (orders), lines editor (add/remove rows, wristband picker on order
  lines), PPN switch + rate, notes, live totals; read-only when not Draft;
  related documents panel (quotation ↔ order ↔ deliveries / invoices ↔
  payments) with links.
- Status badges use design tokens only.

## Constraints

- No test files or test tooling; verify with clippy, typecheck, lint,
  scratch scripts, and the app on a scratch data folder.
- Applied migrations never change; `sales` starts at step 1.
- No `i64`/`u64` in DTOs; money crosses as `f64` Rupiah, quantities `u32`.
- EN + ID for every string; design tokens only; brand KEMXTRI.

## Left to the builder

Layout details, table columns beyond those listed, how the lines editor
looks, print typography, file split.
