# Portal Stage 2 — Ordering Implementation Plan

> **Superseded — to be rewritten as hub project 2.** The organizer data now lives in PostgreSQL on the platform hub (see [the platform hub design](../specs/2026-11-30-platform-hub-design.md) and [hub stage 5](2026-11-30-hub-5-portal-on-hub.md)); the device-token sync and Console-to-organizer outbox this plan builds on were retired. Keep it for the product intent only.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Organizers build an order on the portal (event, wristband types, artwork with Fill/Fit, QR and sequential-number add-ons, generated or uploaded data, proofs they approve, pickup, price) and submit it. The shop reviews it in Console (Sales → Web Orders) and approves or requests changes.

**Architecture:** The Console's artwork, dataset and merge rules become public pure functions. A new crate `kemxtri-portal-studio` maps a portal wristband type to Console columns, a canvas layout, proofs and the preflight, so the engine service (proofs on the site) and Console (review and, in stage 3, the project) run the same code. The server stores orders and files, keeps the status machine and an event log, and accepts idempotent commands from Console.

**Tech Stack:** as stage 1, plus the Console engine crates inside the engine service.

**Spec:** `docs/superpowers/specs/2026-11-30-organizer-portal-design.md` (stage 2 of 5). **Builds on:** `docs/superpowers/plans/2026-11-30-portal-1-foundation.md` (merged).

## Global Constraints

- No test files or test tooling in the repo. Verify with:
  - scratch scripts outside the repo;
  - Console via CDP on scratch data;
  - the web app on a scratch `PORTAL_DATA_DIR`.
- Never touch `%APPDATA%\KEMXTRI`. Work in worktree branch `feat/portal-2-ordering`. Back up the real DB to `%APPDATA%\KEMXTRI-portal-backup\kemxtri-before-portal-2-<date>.db` before merging.
- **Console output must stay identical** after the shared-code refactor:
  - same preset elements;
  - same preflight issues;
  - same artwork facts;
  - same table reading;
  - `bindings.ts` type names unchanged.
- Portal limits equal Console limits:
  - artwork PDF/PNG/JPG ≤ 5 MB, 225×20 mm exact or Fill/Fit;
  - data .csv/.txt/.xlsx/.xls/.ods ≤ 20 MB, ≤ 100,000 rows, ≤ 50 columns;
  - quantity 1–100,000;
  - type name 1–120 (unique per order ignoring case), category 1–40;
  - UID prefix 0–4 A–Z/0–9 and hex 4–10 with 16^len ≥ 10 × rows;
  - sequential prefix 0–4, digits 1–6, start 0–999,999, last number fits;
  - 1–20 types per order; event name 1–120; notes 0–500.
- Every order status from the spec exists from this stage on, because the server's CHECK constraint can't change without a table rebuild:
  `draft, awaitingReview, changesRequested, quoteOffered, awaitingPayment, paid, inProduction, printed, readyForPickup, shipped, completed, cancelled, expired`.
- i18n, brand, tokens, DTO rules, money rules, secrets and backslash gotcha are as in stage 1. Console strings go in `portal.ts`; web strings go in `apps/web/main/src/lib/i18n/{en,id}/orders.ts`.
- Gate `pnpm check` green → fast-forward master → restart the dev app → `pnpm portal:deploy` if the VPS exists.

## Review Focus

- **An organizer guessing another organizer's ids** (order id, item id, file sha256 in a URL or server fn). Always 404, never 403 (no existence leak). → Task 4 check.
- **The same order open in two tabs.** One tab changes the artwork after the other approved the proof. Submit refuses because the approved proof hash no longer matches, and the item shows "Proof needs approval". → Task 4 check.
- **Console crashes after applying an event but before saving the cursor.** Re-applying `submitted` upserts the same `portal_orders` row (no duplicate). Re-sending a command with the same key returns the stored result. → Tasks 6 and 7 checks.
- **An uploaded file whose first row is data, not a header** (all numbers), or with a QR column full of duplicates. The header toggle changes the row count and quantity. Duplicates are listed (first 50) and Submit needs "I confirm duplicates are intended". → Task 5 check.
- **Approval in Console while the organizer withdraws at the same moment.** The server applies whichever arrives first, and the other gets `409 error.portal.transition`. Console shows the order's current status and keeps it unchanged locally. → Task 6 check.

---

### Task 1: Shared Rust refactor (pure artwork, dataset, merge functions)

**Files:**

- Modify: `crates/modules/artwork/src/application/facade.rs`, `lib.rs`: new `pub fn inspect_file(file_name: &str, bytes: &[u8]) -> Result<ArtworkFileDto, ArtworksError>` (the body of today's `Artworks::inspect`, which now delegates).
- Modify: `crates/modules/dataset/src/application/table.rs`, `infrastructure/table_file.rs`, `lib.rs`:
  - `pub fn read_table_bytes(file_name: &str, bytes: &[u8]) -> Result<TablePreviewDto, DatasetsError>`;
  - `pub fn table_data_bytes(file_name: &str, bytes: &[u8], has_header: bool) -> Result<(Vec<String>, Vec<Vec<String>>), DatasetsError>`;
  - the path versions read the file and call these; the format comes from the extension, as today.
- Also in the dataset crate: `pub fn validate_columns(columns: &[ColumnInput], rows: u32) -> Result<(), DatasetsError>` (today's pure part of `check_columns`), and `pub fn generated_value(kind: &ColumnKindDto, row: u32) -> Option<String>`, which returns `Some` for Sequential/Static (the exact value the dataset would store for 1-based `row`) and `None` for Uid/Imported.
- Modify: `crates/modules/merge/src/application/facade.rs`, `lib.rs`. New free functions `pub fn qr_panel_preset(cut: CutDto, column: &str) -> Vec<ElementDto>` and `pub fn number_panel_preset(cut: CutDto, with_qr: bool, column: &str, value: &str) -> ElementDto`, which use `EngineMetrics` directly; the `Layouts` methods delegate.
- Move from `apps/native/console/src-tauri/src/workflows/canvas.rs` into `crates/modules/merge/src/application/check.rs`:
  - `preflight`, `column_index`, `row_values`, `drawable`, `problem`, `soft_problem`, `Tally`;
  - `PreflightIssueDto`, `PreflightKindDto`, `RecordPreviewDto` (same names, so the bindings stay identical).
    Export them from `kemxtri_merge`. `canvas.rs` and `generate.rs` import them.

- [ ] **Step 1:** Before changing anything, build a scratch harness at the current master commit that prints, as JSON:
  - `qr_panel_preset` for left/right;
  - `number_panel_preset` for (left/right × with_qr) with value `000123`;
  - `preflight` over a 3-element layout and 5 rows that include an empty value and an unsupported character;
  - artwork inspect of `docs/reference/Artwork.pdf`;
  - `read_table` of a scratch CSV and a scratch XLSX.
- [ ] **Step 2:** Do the refactor.
- [ ] **Step 3:** `cargo clippy --workspace --all-targets -- -D warnings` and `pnpm bindings`. Expected: clean, and `git diff --stat apps/native/console/src/lib/ipc/bindings.ts` is empty.
- [ ] **Step 4:** Run the harness against the new code, then diff the JSON. Expected: identical, except preset element ids (UUIDv7) — compare with ids blanked.
- [ ] **Step 5:** Commit `refactor: pure artwork, dataset and merge functions for the portal`.

### Task 2: Order model (`kemxtri-portal-core`) and `kemxtri-portal-studio`

**Files:**

- Create: `crates/portal-core/src/order.rs`; extend `protocol.rs`; re-run `pnpm portal:types`.
- Create: `crates/portal-studio/` (package `kemxtri-portal-studio`; deps portal-core, kemxtri-artwork, kemxtri-dataset, kemxtri-merge, kemxtri-engine, sha2, base64): `src/{lib.rs, columns.rs, proof.rs, check.rs}`.

**Interfaces (produces), `order.rs`** (serde camelCase, specta):

- `OrderStatus` with the 13 statuses of Global Constraints, `as_str()`.
- `Cut { Left, Right }`.
- `Fit { Exact, Fill, Fit }`.
- `ArtworkRef { sha256, ext, name }`.
- `UidSpec { prefix: String, length: u32 }`.
- `SeqSpec { prefix: String, digits: u32, start: u32 }`.
- `DataSource` (serde tag `kind`):
  - `Generated { uid: Option<UidSpec>, sequential: Option<SeqSpec> }`;
  - `Uploaded { sha256, ext, name, has_header: bool, qr_column: Option<u32>, number_column: Option<u32>, duplicates_confirmed: bool }`.
- `ItemSpec { id, name, category, material, cut: Cut, artwork: Option<ArtworkRef>, fit: Fit, qr: bool, number: bool, data: Option<DataSource>, quantity: u32 }`.
- `Billing { name, contact_person, phone, email, address, city, postal_code, tax_id }`.
- `Delivery` (tag `kind`): `Pickup` in this stage.
- `OrderSnapshot { id, number, account_id, event_name, event_date, notes, billing: Billing, delivery: Delivery, items: Vec<ItemSpec>, price_version: Option<u32>, quote: Option<Quote>, quote_requested: bool, submitted_at_ms: f64 }`.
- `pub fn check_item(item: &ItemSpec) -> Vec<ItemProblem>`. `ItemProblem` is an enum of keys: `name`, `category`, `material`, `artwork`, `addons` (neither QR nor number is allowed — a type with no add-ons needs no data), `data`, `columns`, `quantity`.

**Interfaces (produces), protocol additions:**

- `Event { seq: f64, order_id: String, at_ms: f64, body: EventBody }`, where `EventBody` (tag `kind`) is `Submitted { order: OrderSnapshot }`, `Withdrawn`, or `CancelledByOrganizer`.
- `Command { key: String, order_id: String, action: CommandAction }`, where `CommandAction` (tag `kind`) is `RequestChanges { note: String }` (1–500), `Approve`, or `Cancel { note: String }`.
- `CommandResult { status: OrderStatus }`.

**Interfaces (produces), `kemxtri-portal-studio`:**

- `pub const UID_COLUMN: &str = "UID"; pub const NUMBER_COLUMN: &str = "Number";`
- `pub fn columns_for(item: &ItemSpec) -> Vec<ColumnInput>`: Generated → UID (`Uid { prefix, length }`) and/or Number (`Sequential { prefix, digits, start }`), in that order.
- `pub fn sample_rows(item: &ItemSpec, table: Option<&(Vec<String>, Vec<Vec<String>>)>) -> Vec<SampleRow>`, where `SampleRow { row: u32, values: Vec<String>, example: bool }`:
  - rows = first, middle (`(n+1)/2`), last, deduplicated;
  - generated UID values are the prefix, `-` when the prefix isn't empty, then `"A1B2C3D4E5"[..length]` (the dataset's UID format), with `example: true`;
  - sequential values are real (`generated_value`);
  - uploaded values come from the file.
- `pub fn layout_for(item: &ItemSpec, column_names: &[String], first_values: &[String]) -> Vec<ElementDto>`:
  - QR → `qr_panel_preset(cut, qr column name)`;
  - number → `number_panel_preset(cut, item.qr, number column name, first number value)`.
- `pub fn proof_hash(item: &ItemSpec) -> String`: sha256 hex of the canonical JSON of `{artwork.sha256, fit, cut, qr, number, data, quantity}`.
- `pub fn render_proof(item: &ItemSpec, artwork_bytes: &[u8], table: Option<…>, width_px: u32) -> Result<Vec<ProofImage>, StudioError>`, where `ProofImage { row: u32, values: Vec<String>, example: bool, png: Vec<u8> }`. It uses `render_wristband_pdf` (no 180° rotation) and `HayroRasterizer::render_png`; width 2250 px by default.
- `pub fn preflight_item(item: &ItemSpec, table: Option<…>) -> Vec<PreflightIssueDto>`: over all rows; generated UIDs use the example value for every row.
- `pub fn duplicates(rows: &[Vec<String>], column: usize, limit: usize) -> (u32, Vec<Duplicate>)`, where `Duplicate { value, rows: Vec<u32> }` and the first number is the total count of duplicated values.

- [ ] **Step 1:** Implement both.
- [ ] **Step 2:** Clippy clean; `pnpm portal:types` regenerates the TS types.
- [ ] **Step 3:** Scratch check:
  - `columns_for` + `dataset::validate_columns` refuses UID length 4 for 70,000 rows (capacity);
  - `sample_rows` for 1 row returns one row, and for 2 rows returns rows 1 and 2;
  - the `render_proof` PNG of `docs/reference/Artwork.pdf` with QR + number (left cut) is pixel-identical to Console's `record_preview` for the same layout and values at 2250 px (harness from Task 1);
  - changing only `item.name` keeps `proof_hash`, while changing `fit` changes it.
- [ ] **Step 4:** Commit `feat(portal): order model and studio mapping`.

### Task 3: Engine service endpoints

**Files:** `apps/web/engine/src/{files.rs, artwork.rs, data.rs, proof.rs}`, `main.rs` (routes). Files are read from `ENGINE_FILES_DIR` (default `/data/files`, mounted read-only) as `<sha256>.<ext>`. The sha must match `^[0-9a-f]{64}$` and the ext must be one of the allowed list, otherwise 404.

**Interfaces (produces), all `POST` JSON:**

- `/artwork/inspect {sha256, ext}` → `ArtworkFileDto` (from Task 1).
- `/artwork/preview {sha256, ext, fit, widthPx}` → `image/png`: the artwork alone, placed by `fit`.
- `/data/read {sha256, ext, name}` → `TablePreviewDto`.
- `/data/check {item: ItemSpec}` → `DataCheck { rows: u32, columns: Vec<String>, duplicateCount: u32, duplicates: Vec<Duplicate>, problems: Vec<ItemProblem> }`. Duplicates are for the QR column and limited to 50.
- `/proof {item: ItemSpec}` → `{ hash: String, images: { row, values, example, pngBase64 }[] }`.
- `/preflight {item: ItemSpec}` → `PreflightIssueDto[]`.

Errors are `422 {key, params}` using the existing Rust message keys (`error.artwork.*`, `error.data.*`). Proofs and preflight on 100,000 rows must finish within the 10 s timeout; measure, and if they don't, raise the timeout for `/preflight` to 30 s.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Clippy clean.
- [ ] **Step 3:** Scratch, with files copied into a scratch `ENGINE_FILES_DIR`:
  - a 2-page PDF → 422 `error.artwork.*`;
  - a 300×20 mm PNG → `exact: false`;
  - `/proof` without `fit` on a non-exact image → 422;
  - a 100,000-row CSV `/preflight` completes; note the time.
- [ ] **Step 4:** Commit `feat(portal): engine artwork, data, proof and preflight`.

### Task 4: Server — files, orders, status machine

**Files:**

- Migration step 3 in `apps/web/main/src/server/db/migrations.ts` (all `STRICT`):
  - `files(sha256 TEXT PRIMARY KEY, ext TEXT NOT NULL, size INTEGER NOT NULL, created_at_ms INTEGER NOT NULL)`;
  - `user_files(user_id TEXT NOT NULL, sha256 TEXT NOT NULL REFERENCES files, name TEXT NOT NULL, PRIMARY KEY (user_id, sha256))`;
  - `number_sequences(year INTEGER PRIMARY KEY, last INTEGER NOT NULL)`;
  - `orders(id TEXT PRIMARY KEY, number TEXT NOT NULL UNIQUE, user_id TEXT NOT NULL, status TEXT NOT NULL CHECK (status IN (<13 statuses>)), event_name TEXT NOT NULL, event_date TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '', delivery TEXT NOT NULL DEFAULT '{"kind":"pickup"}', billing TEXT, price_version INTEGER, quote TEXT, quote_requested INTEGER NOT NULL DEFAULT 0, review_note TEXT NOT NULL DEFAULT '', created_at_ms INTEGER NOT NULL, updated_at_ms INTEGER NOT NULL, submitted_at_ms INTEGER)`;
  - `order_items(id TEXT PRIMARY KEY, order_id TEXT NOT NULL REFERENCES orders ON DELETE CASCADE, position INTEGER NOT NULL, spec TEXT NOT NULL, approved_hash TEXT, approved_at_ms INTEGER)`;
  - `order_history(id INTEGER PRIMARY KEY AUTOINCREMENT, order_id TEXT NOT NULL REFERENCES orders ON DELETE CASCADE, status TEXT NOT NULL, actor TEXT NOT NULL CHECK (actor IN ('organizer','shop','system')), note TEXT NOT NULL DEFAULT '', at_ms INTEGER NOT NULL)`;
  - `order_events(seq INTEGER PRIMARY KEY AUTOINCREMENT, order_id TEXT NOT NULL, body TEXT NOT NULL, at_ms INTEGER NOT NULL)`;
  - `console_commands(key TEXT PRIMARY KEY, result TEXT NOT NULL, at_ms INTEGER NOT NULL)`.
- Create in `apps/web/main/src/server/`:
  - `files.ts`:
    - `saveUpload(userId, file: File, kind: "artwork" | "data")`: checks the size limit before buffering (5 MB / 20 MB), checks the ext against the allowed list, hashes, writes `files/<sha>.<ext>` via `.part` + rename when absent, and inserts `files` + `user_files`;
    - `ownFile(userId, sha)` returns the row or throws `notFound`.
  - `orders/numbering.ts`: `nextNumber(now)` → `WEB-YYYY-NNNN` (Asia/Jakarta year), in the same transaction as the insert.
  - `orders/transitions.ts`: `apply(order, action, actor)` → new status or `TransitionError`. Organizer actions:
    - `submit`: draft|changesRequested → awaitingReview;
    - `withdraw`: awaitingReview → draft;
    - `delete`: draft only;
    - `cancel`: draft|changesRequested|awaitingReview|awaitingPayment → cancelled.
      Shop actions:
    - `requestChanges`: awaitingReview → changesRequested;
    - `approve`: awaitingReview → awaitingPayment;
    - `cancel`: any non-final status before `paid` → cancelled.
  - `orders/service.ts`: server fns, each calling `requireSession` and loading by `(id, user_id)` (404 otherwise):
    - `listOrders`, `createOrder({ eventName })`, `getOrder(id)`, `updateOrder(id, {eventName, eventDate, notes})` (editable only in draft|changesRequested);
    - `addItem`, `updateItem(id, itemId, spec)` (any change to a proof-relevant field clears `approved_hash`), `removeItem`, `reorderItems`;
    - `itemProof(id, itemId)` (engine `/proof`; PNGs cached at `proofs/<hash>-<row>.png`);
    - `approveProof(id, itemId, hash)` (refused unless `hash === proof_hash(current spec)`; the hash is recomputed via engine `/proof`);
    - `itemCheck(id, itemId)`;
    - `priceOrder(id)` (engine `/price` with the newest table; shipping 0 for pickup);
    - `submitOrder(id)`: complete profile, ≥ 1 item, every `check_item` clean, every approved hash current, preflight without errors, duplicates confirmed, price without errors or `quoteRequested`. It snapshots billing + price version + quote, writes history + event `submitted` with the full `OrderSnapshot`, all in one transaction;
    - `withdrawOrder`, `cancelOrder`, `deleteOrder`.
  - `routes/api/files.ts`: `POST` multipart upload; `GET ?sha=` streams the file for its owner only.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Typecheck, lint, build.
- [ ] **Step 3:** Scratch script with two users A and B:
  - B reading A's order, item, file and proof → 404;
  - A uploads a 6 MB PDF → 413 `error.portal.fileTooLarge`;
  - A approves a proof, changes `fit` in the same session (the "second tab"), then submits → refused with `proofNeedsApproval` on that item;
  - `submit` → `withdraw` → `submit` gives history of 3 rows and events `submitted`, `withdrawn`, `submitted`;
  - numbers `WEB-2026-0001`, `WEB-2026-0002` stay unique across concurrent creates (20 parallel requests).
- [ ] **Step 4:** Commit `feat(portal): orders, files and status machine`.

### Task 5: Order builder UI

**Files** in `apps/web/main/src/`:

- `routes/_account/orders/index.tsx` (list: number, event, status badge, total, updated);
- `routes/_account/orders/$orderId.tsx` (overview);
- `routes/_account/orders/$orderId.items.$itemId.tsx` (editor);
- `features/orders/{status-badge.tsx, item-card.tsx, artwork-step.tsx, addons-step.tsx, data-step.tsx, proof-step.tsx, price-summary.tsx, timeline.tsx, submit-bar.tsx}`;
- `lib/i18n/{en,id}/orders.ts`.

**What each screen does (spec "Order flow and statuses", "Design", "Data"):**

- **Overview:**
  - event name, date (with the estimated ready date = today + lead days in working days Mon–Fri, and a warning when the event date is earlier);
  - notes;
  - types as cards (artwork thumbnail, material, quantity, add-ons, "Proof approved" / "Needs approval");
  - delivery "Pickup at <shop address from env `CONTACT_ADDRESS`>";
  - price summary (lines, PPN, total, or "Custom price requested");
  - timeline;
  - action bar (Submit / Withdraw / Cancel / Delete by status);
  - review note shown when changes were requested.
- **Editor steps:**
  1. Details: name, category, material from the price table, cut side with a left/right diagram.
  2. Artwork: upload, facts (size, dpi; warning < 300), Fill/Fit choice with a live `/artwork/preview` when not exact.
  3. Add-ons: QR, Sequential number.
  4. Data: Generated (UID prefix/length, number prefix/digits/start, quantity) or Upload (file, header toggle, column mapping per add-on, rows = quantity, duplicates list + confirm checkbox).
  5. Proof: the three images with row numbers and an "Example" label where `example`, a checkbox "I checked the text, colours, cut side and codes", and Approve.
- Editing is disabled outside draft|changesRequested.

- [ ] **Step 1:** Implement with `@workspace/ui` components and design tokens. Mobile first: every step works at 390 px.
- [ ] **Step 2:** Typecheck, lint, build.
- [ ] **Step 3:** Browser check on dev (scratch data, local engine), screenshots at 390 px and 1280 px:
  - build an order with two types: generated QR + number, and an uploaded CSV whose first row is numeric;
  - toggling the header changes rows by 1;
  - a CSV with 3 duplicate QR values blocks Submit until confirmed;
  - approve both proofs, then submit → status "Awaiting review";
  - withdraw → editable again.
- [ ] **Step 4:** Commit `feat(portal): order builder`.

### Task 6: Console API — events, commands, files

**Files:**

- `routes/api/console/events.ts`: `GET ?after=<seq>&limit=100` → `Event[]` in seq order.
- `routes/api/console/commands.ts`: `POST Command` → `CommandResult`. If `key` exists in `console_commands`, it returns the stored result. Otherwise it applies the shop transition in one transaction (history actor `shop`, `review_note` for requestChanges, `order_events` untouched) and stores the result. Errors:
  - `409 {key:"error.portal.transition", params:{status}}`;
  - `404` for an unknown order.
- `routes/api/console/files.ts` / `files.$sha.ts` from stage 1 now list and stream the real store.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Typecheck, lint, build.
- [ ] **Step 3:** Scratch:
  - the same `approve` key twice → same result, one history row;
  - organizer `withdraw` then Console `approve` → 409 with `status: "draft"`;
  - `events?after=0&limit=2` pages correctly.
- [ ] **Step 4:** Commit `feat(portal): Console events and commands`.

### Task 7: Console — Web Orders

**Files:**

- Modify: `crates/modules/portal`. Migration step 2 creates `portal_orders(id TEXT PRIMARY KEY, number TEXT NOT NULL, status TEXT NOT NULL, snapshot TEXT NOT NULL, customer_id TEXT, quotation_id TEXT, sales_order_id TEXT, invoice_id TEXT, payment_id TEXT, project_id TEXT, error TEXT NOT NULL DEFAULT '', updated_at_ms INTEGER NOT NULL)` and `portal_customers(account_id TEXT PRIMARY KEY, customer_id TEXT NOT NULL)`. Facade methods:
  - `apply_event(&Event) -> Result<()>` (upsert by order id; `submitted` stores the snapshot with status awaitingReview; `withdrawn` → draft; `cancelledByOrganizer` → cancelled);
  - `set_cursor(seq)`;
  - `orders(filter: Option<OrderStatus>) -> Vec<WebOrderDto>`;
  - `order(id) -> WebOrderDto`;
  - `set_status(id, OrderStatus)`;
  - `enqueue(Command)` (key = `<action>:<order id>:<uuid>`).
- Modify: `workflows/portal/sync.rs`. After the outbox it pulls events in pages of 100 and applies each in its own transaction together with `set_cursor`. It then downloads every file named by awaiting-review snapshots into `<data_dir>/portal-files/<sha>.<ext>` (`.part` + rename). For each outbox command result it stores the returned status. On a 409 it sets the returned status and records `error`.
- Create in `src-tauri/src/workflows/portal/orders.rs`:
  - `pub fn order_proofs(state, id, item_id) -> Vec<ProofImageDto>`: `render_proof` from the local files (base64 PNG; DTO with `pngBase64: String`);
  - `pub fn order_item_data(state, id, item_id) -> DataSummaryDto`: rows, columns, first 5 rows, duplicate count.
- Create: commands `list_web_orders`, `get_web_order`, `web_order_proofs`, `web_order_data`, `approve_web_order`, `request_web_order_changes(id, note)`, `cancel_web_order(id, note)`. The actions enqueue a command and set the local status optimistically to the expected one, marked "sending".
- Create:
  - `apps/native/console/src/routes/web-orders/{index.tsx, $orderId.tsx}`;
  - `features/portal/orders/{orders-table.tsx, order-page.tsx, item-review.tsx, review-actions.tsx}`;
  - nav entry Sales → `nav.webOrders` → `/web-orders` with a count badge of awaitingReview (query refetched on the `portal-sync` event);
  - `lib/sidebar-tabs.ts` path.

**Order page:** number, event, date, organizer billing snapshot, delivery. Per type:

- artwork + Console-rendered proofs;
- add-ons and data summary (generated settings or the file name, rows, duplicates confirmed yes/no);
- quantity, material (a warning when that material is no longer in Inventory);
- price lines and total (recomputed with `kemxtri_portal_core::price_order` and the stored price table version; a mismatch shows an error and disables Approve).

Actions: Approve, Request changes (note 1–500), Cancel (note).

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** Clippy, `pnpm bindings`, vite build, typecheck, lint.
- [ ] **Step 3:** CDP on scratch Console data paired with the local web dev server, using the order from Task 5:
  - it appears within 30 s with a badge of 1;
  - the Console proofs match the site's proofs (save both PNGs, then a pixel diff of 0);
  - Request changes → the site shows the note and editing is enabled;
  - resubmit → Approve → site status "Awaiting payment" (payment arrives in stage 3);
  - simulate a lost cursor: stop the app, `UPDATE portal_settings SET event_cursor = 0` in the scratch DB, start it again → every event is re-applied and there's still one `portal_orders` row per order, with the newest status.
- [ ] **Step 4:** Commit `feat(portal): Web Orders review in Console`.

### Task 8: Docs, gate, merge, deploy

- [ ] **Step 1:** Update the README (ordering flow, Web Orders) and the spec's Status line.
- [ ] **Step 2:** `pnpm check`. Expected: green.
- [ ] **Step 3:** Fresh whole-branch review, then a fix pass. Back up the real DB, fast-forward master, restart the dev app, and run `pnpm portal:deploy` if the VPS is set up.
