# Portal Stage 4 — Delivery and Notifications Implementation Plan

> **Superseded — to be rewritten as hub project 2.** The organizer data now lives in PostgreSQL on the platform hub (see [the platform hub design](../specs/2026-11-30-platform-hub-design.md) and [hub stage 5](2026-11-30-hub-5-portal-on-hub.md)); the device-token sync and Console-to-organizer outbox this plan builds on were retired. Keep it for the product intent only.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Organizers can choose courier delivery with live rates (Biteship) when they build an order. The shop enters the tracking number in Console, the portal shows live tracking and completes the order on delivery, and organizers get an email at every status change.

**Architecture:**

- Shipping settings (origin postal code, packaging weight, offered couriers) are published with the price table.
- Weight and rate selection go into the order snapshot, and shipping becomes a price line.
- On the server:
  - a Biteship client handles rates and tracking;
  - a tracking job and an email outbox are processed by the existing job ticker;
  - email templates are in both languages.
- Console adds a Ship action.

**Tech Stack:** as stages 1–3; Biteship REST API; Resend.

**Spec:** `docs/superpowers/specs/2026-11-30-organizer-portal-design.md` (stage 4 of 5; sections "Delivery", "Notifications"; user decision 8). **Builds on:** portal plans 1–3 (merged).

## Global Constraints

- No test files or test tooling in the repo; scratch checks only. Never touch `%APPDATA%\KEMXTRI`. Worktree branch `feat/portal-4-delivery`. Back up the real DB before merging if a Console migration was added.
- Biteship:
  - base `https://api.biteship.com`, header `Authorization: <BITESHIP_API_KEY>`;
  - rates `POST /v1/rates/couriers` with `origin_postal_code`, `destination_postal_code`, `couriers` (comma list), `items[{ name, value, weight, quantity }]`;
  - tracking `GET /v1/trackings/{waybill_id}/couriers/{courier_code}`.
    Check the current Biteship docs before coding, and follow them where they differ.
- Rates and fees are whole Rupiah. Weight in grams = `Σ ceil(quantity × grams_per_100 / 100) + packaging_grams`.
- A courier rate is valid for **24 hours**. Submit refreshes an older rate, and a changed price needs the organizer's confirmation.
- Emails never block a status change. They go through an outbox with retries, and each is sent at most once per key.
- New env: `BITESHIP_API_KEY`. `MAIL_FROM` needs a domain verified at Resend (SPF/DKIM DNS records, documented in `deploy/portal/README.md`).
- i18n, brand, tokens, DTO rules and secrets are as in stage 1. Email copy goes in `apps/web/main/src/lib/i18n/{en,id}/emails.ts`.
- Gate `pnpm check` green → fast-forward master → restart the dev app → deploy.

## Review Focus

- **A postal code no courier serves, or Biteship down.** The courier option shows "No courier delivers to this postal code — choose pickup" (or "Rates unavailable, try again"), and pickup still submits. → Task 2 check.
- **A rate that changed between choosing and submitting** (older than 24 h). Submit stops, shows the old and new shipping fee and total, and goes through only after "Use the new price". → Task 2 check.
- **A tracking number typed wrong.** Ship can be repeated while the order is Shipped. The portal shows the new number, and the "shipped" email goes out again only for a new number. → Task 3 check.
- **The email provider failing for an hour.** Status changes still happen. The outbox retries (1, 5, 15, 60 min, then hourly up to 24 h), the order still receives each email exactly once, and failures are logged. → Task 5 check.
- **Courier tracking never reporting delivery.** The order stays Shipped until the shop marks it Completed in Console. Tracking stops polling 30 days after shipping. → Task 4 check.

---

### Task 1: Shipping settings and weight

**Files:**

- `crates/portal-core/src/price.rs`:
  - add `pub shipping: Option<ShippingSettings>` (serde default) to `PriceTable`, where `ShippingSettings { origin_postal_code: String, packaging_grams: u32, couriers: Vec<String> }`;
  - `check_table`: postal code 5 digits, packaging 0–5,000, couriers ⊆ `["jne","jnt","sicepat","anteraja","pos","tiki","gojek","grab","paxel"]` and non-empty;
  - `pub fn shipment_grams(table: &PriceTable, items: &[PriceItem]) -> Result<u32, PriceError>` (`UnknownMaterial` for a material not in the table; `Table { field: "shipping" }` when `shipping` is missing);
  - regenerate the TS types.
- `crates/portal-core/src/order.rs`: `Delivery::Courier { address: Address { recipient, phone, address, city, postal_code }, rate: CourierRate { courier_code, service_code, courier_name, service_name, price_rp: f64, etd: String, quoted_at_ms: f64 }, weight_grams: u32 }`.
- Console `features/portal/prices-page.tsx`: a **Shipping** section (origin postal code, packaging grams, courier checkboxes). The spec puts these under Settings → Portal. They live here because they're published with the price table; note this in the spec's Status line.

- [ ] **Step 1:** Implement, clippy, `pnpm portal:types`, `pnpm bindings`, typecheck.
- [ ] **Step 2:** Scratch: Tyvek 100 g/100 × 250 pcs + Art 80 g/100 × 99 pcs + packaging 200 g → 250 + 80 (ceil 79.2) + 200 = 530 g. A table published without `shipping` still parses.
- [ ] **Step 3:** Commit `feat(portal): shipping settings and weight`.

### Task 2: Courier choice on the portal

**Files** in `apps/web/main/src/`:

- `server/shipping/biteship.ts`:
  - `rates({ destinationPostalCode, grams, valueRp, couriers }): Promise<CourierRate[]>`, cheapest first, 10 s timeout, errors mapped to `error.portal.ratesUnavailable`;
  - `track(courierCode, waybill): Promise<Tracking { status, history: { at_ms, note }[] }>`.
- `server/orders/service.ts`:
  - `shippingRates(orderId, address)` (owner, editable status; address validated: recipient 1–80, phone 1–30, address 1–240, city 1–60, postal code 5 digits);
  - `chooseDelivery(orderId, delivery)`;
  - `priceOrder` passes `rate.price_rp` as shipping;
  - `submitOrder` refreshes a rate older than 24 h. If the price changed, it fails with `error.portal.rateChanged {old, new}` and stores the new rate. The next submit with `acceptRate: true` goes through.
- `features/orders/delivery-step.tsx`: Pickup | Courier. For courier: an address form prefilled from the profile, a rate list (courier, service, ETD, price), and a "no courier" or "unavailable" message.

- [ ] **Step 1:** Implement, typecheck, lint, build.
- [ ] **Step 2:** Scratch with the Biteship test key:
  - a real postal code returns rates;
  - postal code `99999` → no rates message;
  - `BITESHIP_API_KEY=bad` → unavailable message, and pickup still submits;
  - set `quoted_at_ms` 25 h back and change the stored price → submit refuses with old and new; accept → submitted with the new shipping line.
- [ ] **Step 3:** Commit `feat(portal): courier delivery with live rates`.

### Task 3: Ship from Console

**Files:**

- `crates/portal-core` protocol:
  - `CommandAction::Shipped { courier_code: String, tracking_number: String }` (tracking 3–40 chars, `[A-Za-z0-9-]`);
  - `EventBody::Delivered { at_ms: f64 }`.
- Server:
  - migration step 5: `shipments(order_id TEXT PRIMARY KEY REFERENCES orders, courier_code TEXT NOT NULL, tracking_number TEXT NOT NULL, status TEXT NOT NULL DEFAULT '', history TEXT NOT NULL DEFAULT '[]', shipped_at_ms INTEGER NOT NULL, checked_at_ms INTEGER, delivered_at_ms INTEGER) STRICT`;
  - transitions: `shipped` from printed (courier orders) → shipped, and again from shipped (updates the number); `completed` from shipped; system `delivered`: shipped → completed.
- Console:
  - `workflows/portal/approve.rs`: the shipping line is already added when shipping > 0 (stage 3). Verify it shows the courier and service in its description: `Shipping · <courier> <service>`.
  - Web Orders action **Ship** (courier orders in printed/shipped): a dialog with courier (prefilled from the snapshot, selectable from the published list) and tracking number.
  - On a `delivered` event → status completed.
  - Pickup orders keep "Mark ready for pickup".

- [ ] **Step 1:** Implement, clippy, bindings, typecheck, lint.
- [ ] **Step 2:** CDP + scratch:
  - ship with `JX123`, then ship again with `JX124` → the portal shows `JX124`, with one history row per ship;
  - a pickup order has no Ship action;
  - a tracking number `JX 12` → validation error.
- [ ] **Step 3:** Commit `feat(portal): shipping from Console`.

### Task 4: Tracking on the portal

**Files:**

- `server/jobs.ts`: every 2 h, for shipped orders with `shipped_at_ms` < 30 days ago, call `track()` and store status and history. On a delivered status: system `delivered` → completed, plus the `delivered` event. Errors are logged and retried next round.
- `features/orders/tracking-card.tsx`: courier, number (copy button), status, history list, the courier's own tracking link when known, and "Refresh" (rate-limited to once per 5 min per order).

- [ ] **Step 1:** Implement, typecheck, lint, build.
- [ ] **Step 2:** Scratch with `PORTAL_JOBS_NOW` and a mocked Biteship response (local HTTP stub via env `BITESHIP_BASE_URL`, honored only outside production):
  - `delivered` → completed + Console status completed after sync;
  - 31 days after shipping → no more calls.
- [ ] **Step 3:** Commit `feat(portal): courier tracking`.

### Task 5: Status emails

**Files:**

- Migration step 6: `email_outbox(key TEXT PRIMARY KEY, order_id TEXT NOT NULL, to_email TEXT NOT NULL, kind TEXT NOT NULL, language TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, next_at_ms INTEGER NOT NULL, sent_at_ms INTEGER, last_error TEXT NOT NULL DEFAULT '') STRICT`.
- `server/notify.ts`: `notify(orderId, kind, uniquePart)` inserts with `key = <kind>:<orderId>:<uniquePart>` (`INSERT OR IGNORE`) in the same transaction as the status change. Uniqueness:
  - a history row id for most kinds;
  - the tracking number for `shipped`;
  - the due date for `expiringSoon`.
- Kinds: `submitted`, `changesRequested`, `approved`, `paid`, `inProduction`, `readyForPickup`, `shipped`, `expiringSoon` (24 h before `payment_due_ms`, by the job), `expired`, `cancelled`, `completed`.
- `server/email/templates.ts`:
  - each kind renders `{ subject, html, text }` in the profile language;
  - plain, brand-styled HTML with the KEMXTRI wordmark as text in caps;
  - the order number, the key facts (total and due date for `approved`; courier and number for `shipped`; the note for `changesRequested`), and a button to the order page.
- `server/jobs.ts`: every minute, send up to 20 due outbox rows through `sendMail`. On failure: `attempts + 1`, next delay 1, 5, 15, 60 min, then hourly, giving up after 24 h with `last_error` set.

- [ ] **Step 1:** Implement, typecheck, lint, build.
- [ ] **Step 2:** Scratch:
  - walk one order through every status with mail logged to stdout → exactly one mail per kind, in the profile's language;
  - `RESEND_API_KEY=bad` → status changes still succeed and the outbox schedules retries; fix the key → each mail is sent once;
  - `expiringSoon` fires once at due − 24 h.
- [ ] **Step 3:** Commit `feat(portal): status emails`.

### Task 6: Docs, gate, merge, deploy

- [ ] **Step 1:** README, the spec's Status line (shipping settings location), `deploy/portal/.env.example` (`BITESHIP_API_KEY`), and DNS notes for Resend in `deploy/portal/README.md`.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Fresh whole-branch review + fix pass, fast-forward master, restart the dev app, deploy, and run one courier order end to end with test keys.
