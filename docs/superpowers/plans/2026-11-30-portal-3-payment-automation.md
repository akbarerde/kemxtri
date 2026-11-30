# Portal Stage 3 — Payment and Automatic Creation in Console Implementation Plan

> **Superseded — to be rewritten as hub project 2.** The organizer data now lives in PostgreSQL on the platform hub (see [the platform hub design](../specs/2026-11-30-platform-hub-design.md) and [hub stage 5](2026-11-30-hub-5-portal-on-hub.md)); the device-token sync and Console-to-organizer outbox this plan builds on were retired. Keep it for the product intent only.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When the shop approves a web order, Console creates the Customer, Sales Order and Invoice and the organizer can pay through Midtrans. A paid order becomes a Payment Received and a ready-to-generate Studio project in Console. The organizer downloads the invoice, the receipt and their code lists, and sees production statuses through to pickup.

**Architecture:**

- Payments and their expiry live on the server, behind a provider interface. Midtrans Snap is the only implementation.
- Console does every ERP and Studio step in one transaction per step, using `_on(conn)` variants of the existing sales workflows and the stage 2 `kemxtri-portal-studio` mapping.
- Sales gains a per-document tax rounding mode. Portal orders use `rupiahDown`.
- Invoices and receipts are pushed by Console as `PrintDocument` data and rendered on both sides by one shared print component.

**Tech Stack:** as stages 1–2; Midtrans Snap API + Snap.js; the new `@workspace/documents` package.

**Spec:** `docs/superpowers/specs/2026-11-30-organizer-portal-design.md` (stage 3 of 5; user decisions 7, 11, 16, 17). **Builds on:** portal plans 1 and 2 (merged).

## Global Constraints

- No test files or test tooling in the repo; scratch checks only. Never touch `%APPDATA%\KEMXTRI`. Worktree branch `feat/portal-3-payment`. Before merging, back up the real DB to `%APPDATA%\KEMXTRI-portal-backup\kemxtri-before-portal-3-<date>.db`, because the sales migration step 2 runs on the real DB.
- **Existing documents never change.** The new `tax_rounding` column defaults to `senHalfUp`, stored totals are not recomputed, and every existing print stays pixel-identical.
- Portal amounts are whole Rupiah, and PPN on portal documents = `floor(subtotal × rate / 10000)` Rupiah. The invoice total in Console must equal the approved quote total exactly, or approval is refused.
- Payment window: **7 days** from approval (invoice due date = approval date + 7). Payment in full only.
- Midtrans: Snap `POST {base}/snap/v1/transactions`, where base is `https://app.sandbox.midtrans.com` or `https://app.midtrans.com` by `MIDTRANS_IS_PRODUCTION`. Status: `GET {api}/v2/{order_id}/status`, where api is `https://api.sandbox.midtrans.com` or `https://api.midtrans.com`. Auth: Basic with the server key. Notification `signature_key` = `sha512(order_id + status_code + gross_amount + server_key)`. Check the current Midtrans docs before coding, and follow them where they differ.
- A notification never counts by itself: the server re-queries the status API, and only `settlement`, or `capture` with `fraud_status = accept`, is paid.
- i18n, brand, tokens, DTO rules and secrets are as in stage 1. New env: `MIDTRANS_SERVER_KEY`, `MIDTRANS_CLIENT_KEY`, `MIDTRANS_IS_PRODUCTION`.
- Gate `pnpm check` green → fast-forward master → restart the dev app → `pnpm portal:deploy`.

## Review Focus

- **Payment that settles after the order expired or was cancelled** (a late virtual-account transfer). It's recorded as paid with `needsRefund`, the order stays closed, no project is built, and Web Orders shows "Paid after the order closed — refund needed". → Task 4 check.
- **A forged or replayed notification.**
  - A bad signature → 401, and nothing changes.
  - A valid replay of `settlement` → no second `paid` event.
  - A valid notification whose status-API answer is `pending` → no change.
    → Task 4 check.
- **A missed webhook** (server down when Midtrans called). Before expiring an order, the expiry job asks the status API. "I've paid" on the order page triggers the same check. → Task 4 check.
- **Console offline for days after a payment.** The build runs on the next sync, and the Payment Received date is the settlement date in local time, not the sync date. → Task 6 check.
- **Inventory changed between approval and payment** (material renamed or deleted). The build stops before writing anything, Web Orders shows `error.portal.materialMissing` with Retry, and after the shop fixes Inventory, Retry builds everything once. → Task 6 check.

---

### Task 1: Sales tax rounding mode

**Files:**

- `crates/modules/sales/src/infrastructure/migrations.rs`: step 2. For every table in `schema.sql` that has `tax_rate_bp`, run `ALTER TABLE <t> ADD COLUMN tax_rounding TEXT NOT NULL DEFAULT 'senHalfUp' CHECK (tax_rounding IN ('senHalfUp','rupiahDown'))`.
- `crates/modules/sales/src/domain/mod.rs`:
  - `pub enum TaxRounding { SenHalfUp, RupiahDown }` (serde camelCase, specta);
  - `totals(lines, tax_rate_bp, rounding)`, where `RupiahDown` gives `tax = (subtotal × rate / 10000) / 100 × 100` with integer floor division on non-negative values.
- `application/dto.rs`, `facade*.rs`, `infrastructure/sqlite.rs`: `SalesDraftInput` and `SalesDocumentDto` gain `tax_rounding`; documents made from another copy it, as they copy `tax_rate_bp`.
- `apps/native/console/src/features/sales/amounts.ts`: `salesTotals(sen, rateBp, rounding)`.
- `totals.tsx`: under PPN, when `rupiahDown`, show the note `sales.taxRoundedDown` ("PPN rounded down to whole Rupiah").
- New documents created in Console default to `senHalfUp`, so the manual flow is unchanged.

- [ ] **Step 1:** In a scratch data folder, using the pre-change build, create a quotation, an order, an invoice and a payment with PPN 11% on subtotal Rp1.234.567,00. Record their totals and take print screenshots.
- [ ] **Step 2:** Implement, run `pnpm bindings`, then clippy, typecheck and lint.
- [ ] **Step 3:** Run the new build on that scratch folder:
  - the migration applies;
  - the old documents show identical totals, and their prints match pixel-for-pixel;
  - a scratch `rupiahDown` invoice of subtotal Rp1.234.567 gets tax Rp135.802 (not ,37);
  - an invoice made from a `rupiahDown` order is `rupiahDown`.
- [ ] **Step 4:** Commit `feat(sales): per-document tax rounding`.

### Task 2: Sales workflow building blocks

**Files:**

- `crates/modules/sales/src/application/facade.rs`: `pub fn attach_project(&self, order_id: &str, project: ProjectSnapshot, lines: &[(String, WristbandSnapshot)]) -> Result<(), SalesError>`. It is allowed only on a Confirmed order with no project. Each line id must belong to the order, and it sets `wristband_id`/`wristband_name` on those lines. Otherwise it returns `error.sales.projectAttached` / `error.sales.notConfirmed`.
- `apps/native/console/src-tauri/src/workflows/sales.rs`: extract these from the `with_transaction` closures, so the existing commands call them unchanged:
  - `pub(crate) fn finalize_on(conn, kind, id)`;
  - `pub(crate) fn record_payment_on(conn, invoice_id, input, account_id, offset) -> Result<String>`;
  - `pub(crate) fn void_invoice_on(conn, id)`;
  - `pub(crate) fn cancel_order_on(conn, id)`.
- `workflows/wristband.rs`: extract `pub(crate) fn create_on(conn: &Connection, project_id: &str, input: WristbandInput) -> Result<WristbandDto>` (`create` calls it inside its transaction).
- `workflows/dataset.rs`: extract `pub(crate) fn create_on(conn, assets_dir, id, columns)` and `pub(crate) fn import_rows_on(conn, assets_dir, id, file_name, header, rows)`, the bodies of `create` and `import_file` after the file read.
- `workflows/canvas.rs`: extract `pub(crate) fn save_on(conn, assets_dir, id, elements)`.

- [ ] **Step 1:** Implement, then clippy.
- [ ] **Step 2:** CDP regression on scratch data:
  - create a wristband;
  - create and import data;
  - save a canvas;
  - confirm an order;
  - issue an invoice;
  - record and void a payment.
    The journal entries must match those made by the pre-change build (compare `finance_*` rows ignoring ids/timestamps).
- [ ] **Step 3:** Commit `refactor(console): transaction-scoped sales and studio steps`.

### Task 3: Shared print documents

**Files:**

- Create: `packages/documents/` (`@workspace/documents`; package.json, tsconfig from `@workspace/typescript-config`, eslint config, deps `@workspace/ui`, react) with `src/{print-document.tsx, print.css}`.
- Modify: `crates/portal-core/src/protocol.rs` — add `PrintDocument` (serde camelCase, specta), then `pnpm portal:types`:
  - `kind: DocumentKind { Quotation, Delivery, Invoice, Receipt }`
  - `number`, `date`, `due_date: Option`, `valid_until: Option`
  - `status_label: String`, `payment_status_label: Option<String>`
  - `company: CompanyInfo { name, address, phone, email, tax_id, bank_details, footer }`
  - `customer: CustomerInfo { code, name, address, city, tax_id }`
  - `lines: Vec<PrintLine { description, quantity: u32, price_rp: f64, discount_bp: u32, amount_rp: f64 }>`
  - `subtotal_rp: f64`, `tax_rate_bp: Option<u32>`, `tax_rp: f64`, `total_rp: f64`, `tax_rounding: String`
  - `notes`, `invoice_number: Option<String>`
  - `payment: Option<PrintPayment { method_label, reference, amount_rp: f64 }>`
- `print-document.tsx` exports `PrintDocumentView({ doc, labels, formatMoney, formatDate })`. `labels` is a plain object of strings, so each app passes its own translations.
- Modify: `apps/native/console/src/features/sales/print/sales-print.tsx`. It builds a `PrintDocument` from `SalesDocumentDto` + company and renders `PrintDocumentView`. Add `canPrint` for `payment`, a receipt print on the Payment Received page.

- [ ] **Step 1:** Take screenshots of the current quotation, delivery order and invoice prints, using a print-emulated CDP capture at A4 size.
- [ ] **Step 2:** Implement, then typecheck, lint and build.
- [ ] **Step 3:** Pixel diff the same prints against Step 1. Expected: 0 changed pixels. A new receipt prints with the RCV number, date, invoice number, amount, method, reference and "Paid".
- [ ] **Step 4:** Commit `feat(documents): shared print layout and receipts`.

### Task 4: Server — payments, documents, expiry

**Files:**

- Migration step 4:
  - `ALTER TABLE orders ADD COLUMN approved_at_ms INTEGER`, `payment_due_ms INTEGER`, `total_rp INTEGER`;
  - `payments(id TEXT PRIMARY KEY, order_id TEXT NOT NULL REFERENCES orders, provider TEXT NOT NULL, provider_order_id TEXT NOT NULL UNIQUE, amount_rp INTEGER NOT NULL, status TEXT NOT NULL CHECK (status IN ('pending','paid','expired','failed','cancelled')), method TEXT NOT NULL DEFAULT '', transaction_id TEXT NOT NULL DEFAULT '', settled_at_ms INTEGER, needs_refund INTEGER NOT NULL DEFAULT 0, raw TEXT NOT NULL DEFAULT '', created_at_ms INTEGER NOT NULL)`;
  - `documents(order_id TEXT NOT NULL REFERENCES orders, kind TEXT NOT NULL CHECK (kind IN ('invoice','receipt')), body TEXT NOT NULL, updated_at_ms INTEGER NOT NULL, PRIMARY KEY (order_id, kind))`;
  - `code_lists(order_id TEXT NOT NULL, item_id TEXT NOT NULL, sha256 TEXT NOT NULL, PRIMARY KEY (order_id, item_id))`.
    All tables `STRICT`.
- Protocol additions (`portal-core`):
  - `CommandAction::Approve { invoice: PrintDocument, total_rp: f64 }` replaces the stage 2 `Approve`;
  - `ProjectBuilt { receipt: PrintDocument }`, `Printed`, `ReadyForPickup`, `Completed`, `DocumentUpdated { doc: PrintDocument }`;
  - `EventBody::Paid { payment: PaymentInfo { provider_order_id, transaction_id, method, amount_rp: f64, settled_at_ms: f64 } }`, `Expired`, `PaidAfterClose { payment: PaymentInfo }`.
- Transitions (`orders/transitions.ts`):
  - `approve`: awaitingReview → awaitingPayment. It requires `total_rp` equal to the submitted quote total, stores the invoice document, and sets `payment_due_ms = now + 7 d`;
  - system `paid`: awaitingPayment → paid;
  - shop `projectBuilt`: paid → inProduction (stores the receipt);
  - `printed`: inProduction → printed;
  - `readyForPickup`: printed → readyForPickup;
  - `completed`: readyForPickup|shipped → completed;
  - system `expire`: awaitingPayment → expired;
  - shop `cancel`: additionally allowed from paid|inProduction|printed|readyForPickup.
- Create in `apps/web/main/src/server/payments/`:
  - `provider.ts`: `interface PaymentProvider { charge(order, amountRp): Promise<{ providerOrderId, token, redirectUrl }>; status(providerOrderId): Promise<{ state: "pending" | "paid" | "expired" | "failed", method, transactionId, settledAtMs, grossRp }>; cancel(providerOrderId): Promise<void> }`;
  - `midtrans.ts`: `providerOrderId = <order number>-<attempt>`, `gross_amount = total_rp`, one `item_details` row per invoice line plus PPN summing exactly to the gross, `expiry` ending at `payment_due_ms`;
  - `service.ts`:
    - `startPayment(orderId)` (owner; awaitingPayment; reuses a pending charge that is still valid);
    - `refreshPayment(orderId)` (re-queries the newest charge);
    - `settle(providerOrderId)` (idempotent: marks paid; if the order is awaitingPayment and gross = total, then paid + history + `paid` event; else `needs_refund = 1` + `paidAfterClose` event).
- Create: `routes/api/payments/midtrans.ts` (`POST` notification: verify signature → `settle` after the status re-query → always 200 for valid signatures, 401 otherwise).
- Modify: `server/jobs.ts`. Every minute, for awaitingPayment orders past `payment_due_ms`: run `refreshPayment` first; if still unpaid, cancel the charge, set expired, and emit the `expired` event.
- Create:
  - `routes/api/console/code-lists.ts` (`POST ?order=&item=` with a `text/csv` body ≤ 20 MB → stored in the file store and `code_lists`);
  - `routes/api/orders/$orderId.codes.$itemId.ts` (owner; `?format=csv|xlsx`; xlsx through engine `POST /codes/xlsx {sha256}`, added to `apps/web/engine` with `rust_xlsxwriter`; file name `<number>-<type name>.<ext>`).

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Typecheck, lint, build; clippy for the engine.
- [ ] **Step 3:** Scratch, using the Midtrans sandbox and a local tunnel or a mocked notification body signed with the sandbox key:
  - pay by QRIS simulator → paid within seconds, one `paid` event;
  - replay the same notification → no second event;
  - flip one char of the signature → 401;
  - expire an order with `PORTAL_JOBS_NOW`, then settle a charge for it → `needs_refund`, `paidAfterClose`, order stays expired;
  - a stopped webhook (no notification) + "I've paid" → paid through `refreshPayment`.
- [ ] **Step 4:** Commit `feat(portal): Midtrans payments, documents and expiry`.

### Task 5: Console — approval creates Customer, Sales Order, Invoice

**Files:**

- `apps/native/console/src-tauri/src/workflows/portal/approve.rs`: `pub fn approve(state: &AppState, order_id: &str, utc_offset_minutes: i32) -> Result<(), CommandError>`. In this order:
  1. Recompute `price_order(table v<snapshot.price_version>, items, shipping)` and require it to equal `snapshot.quote` (else `error.portal.priceMismatch`).
  2. In one transaction:
     - Customer = `portal_customers[account_id]`, or `Partners::add(Customer, PartnerInput { code: next_code, name: billing.name, contact_person, phone, email, address, city, tax_id, payment_terms_days: 0, notes: "KEMXTRI for Organizers" })` + link. An inactive linked customer → `error.portal.customerInactive`.
     - `create_order` + `save_order`:
       - one line per type `"<type name> · <material>"`, quantity, price = unit Rp, discount 0;
       - a shipping line `portal.shippingLine` (English "Shipping"; the description text stays English like other stored copy) when shipping > 0;
       - `tax_rate_bp` from the table, `tax_rounding: rupiahDown`, notes = the WEB number.
     - `finalize_on(Order)`.
     - `invoice_from_order(order, customer, terms 7, offset)`, with rounding copied, then `finalize_on(Invoice)`.
     - Require invoice `total_sen == quote.total_rp × 100` (else roll back with `error.portal.totalMismatch`).
     - Store `customer_id`, `sales_order_id`, `invoice_id` in `portal_orders`.
     - Enqueue `Approve { invoice: PrintDocument, total_rp }`.
  3. On any error: roll back, then set `portal_orders.error`, outside the transaction.
- `workflows/portal/documents.rs`: `pub fn print_document(conn, kind, id) -> PrintDocument` (same mapping as `sales-print.tsx`, labels in English for status).
- Modify: commands `approve_web_order` (now calls `approve`) and `retry_web_order` (re-runs the step the order is stuck at: approve or build).
- Modify: Settings → Portal. Add "Payments go to" (Cash & Bank account picker; required before Approve, else `error.portal.receiptAccount`).

- [ ] **Step 1:** Implement, run `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** CDP on scratch data with a submitted test order:
  - Approve → `CUS-0001` with the billing data, SO Confirmed, INV Issued with due date = today + 7, PPN rounded down, journal entry posted;
  - the portal shows the same invoice (number, lines, total);
  - a second order from the same account reuses `CUS-0001`;
  - an edited stored price table version JSON (scratch) → `priceMismatch`, and nothing was created.
- [ ] **Step 3:** Commit `feat(portal): approval creates customer, order and invoice`.

### Task 6: Console — payment builds the Studio project

**Files:**

- `workflows/portal/build.rs`: `pub fn build(state: &AppState, order_id: &str, utc_offset_minutes: i32) -> Result<(), CommandError>`.
  - Before locking the DB:
    - require every file in `<data_dir>/portal-files`;
    - read artwork bytes;
    - run `table_data_bytes` for uploaded data;
    - check each material is an Inventory Material item by name (`error.portal.materialMissing {material}`).
  - In one transaction:
    1. `record_payment_on(invoice, SalesPaymentInput { date: local date of settled_at, amount: total, method: Other, reference: "<providerOrderId> <transactionId>" truncated to 60, notes: "Midtrans" }, receipt account)`.
    2. `Projects::create_project(name = event name, description = "<WEB number> · <billing name>")`.
    3. Per type:
       - `wristband::create_on(name, description "", category, material, quantity, cut)`;
       - `Artworks::import(id, artwork name, bytes, fit)`;
       - generated data → `dataset::create_on(columns_for(item))`, where codes are drawn and registered by the dataset module; uploaded data → `import_rows_on(name, header, rows)`;
       - `canvas::save_on(layout_for(item, column names, first row values read back with row_one))`.
    4. `Sales::attach_project(order, project, line → wristband)`.
    5. Store `payment_id` and `project_id`.
  - After commit:
    - per wristband, `workflows::dataset::csv` → `POST code-lists`;
    - then enqueue `ProjectBuilt { receipt }`.
- Modify: `workflows/portal/sync.rs`. After applying events, run automation:
  - each paid order without `project_id` → `build`;
  - each inProduction order whose wristbands all have `Exports::last_printed` covering every row → enqueue `Printed`;
  - `expired` / `cancelledByOrganizer` for an order with an unpaid invoice → `void_invoice_on` + `cancel_order_on` in one transaction;
  - `paidAfterClose` → set `error = "error.portal.paidAfterClose"`.
    Each step catches its error into `portal_orders.error` and continues with the next order.
- Modify: Web Orders page. Add actions **Mark ready for pickup** (printed), **Mark completed** (readyForPickup) and **Retry** (when `error`), plus links to the customer, SO, invoice, payment and project.

- [ ] **Step 1:** Implement, run `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** CDP + sandbox end to end on scratch data:
  - pay → within one sync: RCV recorded on the chosen account with the settlement date, the project "<event>" with two wristbands at Ready to export, generated UIDs registered in Registry, and the uploaded data imported;
  - Generate both → portal "Printed" → Mark ready → Completed;
  - stop Console for a day-crossing settlement (set `settled_at` to yesterday in the scratch server DB) → the RCV date is yesterday;
  - rename the material in Inventory before paying → `materialMissing`, no project, RCV not recorded; rename it back → Retry builds once.
- [ ] **Step 3:** Commit `feat(portal): paid orders become Studio projects`.

### Task 7: Portal — pay, documents, codes, statuses

**Files** in `apps/web/main/src/`:

- `features/orders/{pay-button.tsx, documents-card.tsx, codes-card.tsx}`;
- `routes/_account/orders/$orderId.invoice.tsx`, `$orderId.receipt.tsx` (print pages using `@workspace/documents` with `labels` from `lib/i18n/{en,id}/documents.ts`);
- the root CSP allowing `https://app(.sandbox).midtrans.com` for scripts and frames.

Order page by status:

- **awaitingPayment:** total, due date (with the countdown text "Pay before 7 Dec 2026, 14:00"), **Pay now** (loads Snap.js with the client key, `snap.pay(token)`), "I've paid" (`refreshPayment`), Invoice link.
- **paid / inProduction / printed / readyForPickup / completed:** receipt link, code list downloads (CSV/XLSX) per type once uploaded, status timeline.
- **expired:** "This order expired because it wasn't paid within 7 days." The organizer can create a new order.
- **Cancelled after payment:** "Contact us about your refund" with the contact details.

- [ ] **Step 1:** Implement, then typecheck, lint and build.
- [ ] **Step 2:** Browser check against the sandbox:
  - pay with the QRIS and VA simulators;
  - invoice and receipt pages print on one A4 page;
  - code CSV/XLSX downloads open with the same values as Console's data;
  - an expired order shows the expiry message and has no Pay button;
  - 390 px screenshots.
- [ ] **Step 3:** Commit `feat(portal): payment, documents and codes for organizers`.

### Task 8: Docs, gate, merge, deploy

- [ ] **Step 1:** README (payments, automation, receipt print), the spec's Status line, and `deploy/portal/.env.example` (Midtrans keys). Add a note in `deploy/portal/README.md` to set the Midtrans notification URL to `https://<domain>/api/payments/midtrans`.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Fresh whole-branch review + fix pass, back up the real DB, fast-forward master, restart the dev app, deploy, and run one sandbox order end to end on the VPS.
- [ ] **Step 4:** Tell the user that the portal can launch now with pickup only, which needs live Midtrans keys after their business verification, or wait for stage 4.
