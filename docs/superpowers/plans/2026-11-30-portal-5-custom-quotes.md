# Portal Stage 5 — Custom Quotes Implementation Plan

> **Superseded — to be rewritten as hub project 2.** The organizer data now lives in PostgreSQL on the platform hub (see [the platform hub design](../specs/2026-11-30-platform-hub-design.md) and [hub stage 5](2026-11-30-hub-5-portal-on-hub.md)); the device-token sync and Console-to-organizer outbox this plan builds on were retired. Keep it for the product intent only.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An organizer can ask for a custom price (always allowed, required above the quote threshold). The shop sets the prices in Console, which sends a Quotation. The organizer accepts it, after which Console makes the order and invoice and payment opens; or the organizer declines it, and the order returns to draft.

**Architecture:**

- `kemxtri-portal-core` prices from given unit prices with the same rounding as the price table.
- The server adds the `quoteOffered` steps to its status machine (the status already exists since stage 2).
- Console turns "Set prices" into a Sales Quotation (`rupiahDown`), and an accepted offer into the Sales Order + Invoice through the stage 3 approval code.

**Tech Stack:** as stages 1–4.

**Spec:** `docs/superpowers/specs/2026-11-30-organizer-portal-design.md` (stage 5 of 5; section "Custom quote"; user decision 6). **Builds on:** portal plans 1–4 (merged).

## Global Constraints

- No test files or test tooling in the repo; scratch checks only. Never touch `%APPDATA%\KEMXTRI`. Worktree branch `feat/portal-5-quotes`.
- Custom unit prices are whole Rupiah, 0–4,000,000,000 per piece. Shipping is the snapshot's (pickup = 0). PPN comes from the order's price table version, rounded down to whole Rupiah.
- **My calls** (record them in the spec's Status line):
  - an offer is valid **7 days** (Quotation valid-until = offer date + 7). An unanswered offer returns the order to Draft, and Console marks the Quotation Rejected;
  - the 7-day payment window starts when the invoice reaches the portal, not at acceptance.
- i18n, brand, tokens, DTO rules and secrets are as in stage 1.
- Gate `pnpm check` green → fast-forward master → restart the dev app → deploy.

## Review Focus

- **An order above the threshold with "custom price" unticked** (or a quantity raised past the threshold after ticking it off). Submit always marks it `quoteRequested`, and the portal explains why ("Orders above 50,000 pieces per type get a custom price"). → Task 2 check.
- **The organizer accepts just as the offer expires.** The first to arrive wins. An expired offer refuses Accept with `error.portal.offerExpired`, and an accepted one is never expired by the job. → Task 2 check.
- **Accept arrives while Console is offline.** The portal shows "Preparing your invoice". Pay stays disabled until the invoice document arrives, and the 7-day window starts then. → Task 3 check.
- **The shop edits prices after sending the offer.** Not possible: a Sent Quotation is read-only (existing sales rule). A new price means Cancel the offer, which returns the order to Awaiting review, and then Set prices again with a new quotation. → Task 3 check.
- **A declined or expired offer later resubmitted as a normal priced order** (organizer unticks the request below the threshold). It follows the stage 3 Approve path, and the rejected quotation stays as history on the same web order. → Task 3 check.

---

### Task 1: Pricing from unit prices + protocol

**Files:**

- `crates/portal-core/src/price.rs`:
  - `pub fn quote_from_units(units: &[(u32, i64)], shipping_rp: i64, tax_rate_bp: Option<u32>) -> Result<Quote, PriceError>`;
  - `price_order` is rewritten on top of it, with unchanged results — re-run the stage 1 scratch cases.
- Protocol:
  - `CommandAction::OfferQuote { quotation: PrintDocument, quote: Quote, valid_until_ms: f64 }`;
  - `CommandAction::WithdrawOffer`;
  - `CommandAction::InvoiceReady { invoice: PrintDocument, total_rp: f64 }`;
  - `EventBody::QuoteAccepted`, `QuoteDeclined`, `OfferExpired`;
  - then `pnpm portal:types`.

- [ ] **Step 1:** Implement, clippy, and re-run the stage 1 pricing scratch harness (identical results). New case: units `[(60000, 2100)]`, shipping 0, PPN 1100 → subtotal 126,000,000, tax 13,860,000, total 139,860,000.
- [ ] **Step 2:** Commit `feat(portal): quotes from unit prices`.

### Task 2: Server — request, offer, accept, decline, expire

**Files:**

- Migration step 7: `ALTER TABLE orders ADD COLUMN offer TEXT` (JSON: quote + quotation document + valid_until_ms) and `ALTER TABLE orders ADD COLUMN offer_valid_until_ms INTEGER`.
- `orders/transitions.ts`:
  - submit with `quote_requested` (forced when any item quantity > `quote_above`) → awaitingReview, without a price;
  - shop `offerQuote`: awaitingReview (quote requested) → quoteOffered;
  - shop `withdrawOffer`: quoteOffered → awaitingReview;
  - organizer `acceptQuote`: quoteOffered and now < valid_until → awaitingPayment, with `payment_due_ms` null until `invoiceReady`;
  - organizer `declineQuote`: quoteOffered → draft;
  - system `offerExpired`: quoteOffered past valid_until → draft;
  - shop `approve` on a quote-requested order → 409 (it must be offered).
- `orders/service.ts`: `requestQuote(orderId, on: boolean)` (draft|changesRequested), `acceptQuote`, `declineQuote`.
- Console commands: `offerQuote`, `withdrawOffer`, `invoiceReady` (stores the invoice document, `total_rp`, and `payment_due_ms = now + 7 d`; Pay enabled from then on).
- `server/jobs.ts`: expire offers every minute.
- `server/notify.ts`: kinds `quoteReady` and `offerExpired`.
- UI:
  - `features/orders/price-summary.tsx`: a "Request a custom price" switch, plus the forced state with its reason;
  - `features/orders/offer-card.tsx`: lines, PPN, total, valid until, Accept / Decline, and the quotation print link (`$orderId.quotation.tsx` using `@workspace/documents`);
  - "Preparing your invoice" state.

- [ ] **Step 1:** Implement, typecheck, lint, build.
- [ ] **Step 2:** Scratch:
  - a 60,000-piece type with the switch off → submitted as quote requested, with the reason text;
  - offer → accept → status awaitingPayment, Pay disabled, no due date;
  - an `invoiceReady` command → Pay enabled, due = +7 d;
  - a second order: offer with valid_until in the past via `PORTAL_JOBS_NOW` → Accept → 409 `offerExpired`, and the job sets draft + emails `offerExpired`;
  - decline → draft, editable.
- [ ] **Step 3:** Commit `feat(portal): custom quotes on the portal`.

### Task 3: Console — Set prices, Quotation, accepted offers

**Files:**

- `workflows/portal/quote.rs`:
  - `pub fn offer(state, order_id, units: Vec<f64 /* Rp per piece, whole */>, utc_offset) -> Result<(), CommandError>`:
    1. `quote_from_units`;
    2. one transaction: Customer find/create (shared with `approve.rs`, extracted as `customer_for(conn, snapshot)`) → Quotation: `create_draft(Quotation)` + `save_quotation`, with lines as in approve, `rupiahDown`, valid until = date + 7 → `finalize_on(Quotation)` (Sent);
    3. store `quotation_id`;
    4. enqueue `OfferQuote`.
  - `pub fn withdraw_offer(state, order_id)`: Quotation → Rejected (existing sales action), enqueue `WithdrawOffer`.
  - `pub fn accepted(state, order_id, offset)`: Quotation → Accepted; Sales Order via `create_from(Quotation → Order)`; `finalize_on(Order)`; invoice as in `approve` (terms 7); require total = offer total; store ids; enqueue `InvoiceReady`.
  - `pub fn rejected(state, order_id)`: Quotation → Rejected, for `quoteDeclined` and `offerExpired` events.
- `workflows/portal/sync.rs` automation:
  - `quoteAccepted` without `sales_order_id` → `accepted`;
  - declined or expired with the quotation still Sent → `rejected`;
  - errors go into `portal_orders.error` with Retry.
- Web Orders page, for quote-requested orders in awaitingReview: a **Set prices** panel (unit price per type, whole Rupiah; shipping and PPN read-only; live totals from the same Rust function via a `preview_web_order_quote` command) with **Send offer**, plus **Withdraw offer** while quoteOffered. Approve is hidden for these orders.

- [ ] **Step 1:** Implement, `pnpm bindings`, clippy, typecheck, lint.
- [ ] **Step 2:** CDP + sandbox on scratch data:
  - set 2,100/pc → QUO Sent with PPN rounded down, and the portal shows the same quotation;
  - accept while Console is stopped → "Preparing your invoice"; start Console → SO from the quotation, INV Issued, Pay enabled; pay → the stage 3 build runs;
  - withdraw offer → QUO Rejected, order Awaiting review, Set prices again → a new QUO number;
  - decline → QUO Rejected; the organizer resubmits below the threshold without a custom price → the normal Approve path, and both documents are linked from the web order.
- [ ] **Step 3:** Commit `feat(portal): custom quotes in Console`.

### Task 4: Docs, gate, merge, deploy

- [ ] **Step 1:** README (custom quotes), the spec's Status line (all 5 stages built, plus the calls above), `deploy/portal/README.md` launch checklist:
  - live Midtrans and Biteship keys;
  - Resend domain verified;
  - Terms/Privacy reviewed by the user;
  - `robots.txt` → Allow;
  - Google OAuth production consent screen.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Fresh whole-branch review + fix pass, fast-forward master, restart the dev app, and deploy. Ask the user whether to launch (switch `robots.txt` and announce), since that's their decision.
