# Inventory to ERP standard — design

Date: 2026-11-28 · Stage of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)
· Builds on [2026-11-26-inventory-design.md](2026-11-26-inventory-design.md)
and [2026-11-28-inventory-stock-design.md](2026-11-28-inventory-stock-design.md)
(this document replaces the latter's allocation rules).

## Intent

The user asked whether Inventory meets an ERP standard; it is a material
list with manual stock in/out and a per-wristband deduction. They said
"Lanjutkan yang belum ada standar ERP" and gave the business fact the
current model gets wrong: **material is bought and counted per sheet, and
one sheet holds 30 wristbands** (the imposition's `SLOTS_PER_SHEET`, 2 × 15
slots of 225 × 20 mm). Today a wristband takes one unit per wristband, so a
1,000-pcs wristband would take 1,000 sheets instead of 34.

## Decided by the user

- Material is stocked in sheets; 1 sheet = 30 wristbands.
- **Approach A** for when material leaves stock: saving a wristband
  **reserves** the sheets it still needs (Available drops, On hand stays);
  **Generate consumes** the sheets it actually prints (On hand drops).
  Reprints consume too.
- Fill every ERP gap listed to them; they did not object to these calls:
  item code, moving-average cost and stock value, minimum stock with "Low
  stock", typed movements with a document reference, Stock Opname as a
  numbered document (draft → post), decimal quantities (up to 3 places).
- **Short stock refuses Generate** (Reprint included): stock never goes
  below zero.

## Goals

1. Material quantities in sheets everywhere (reservations, consumption,
   the wristband form's hint).
2. Each item shows **On hand**, **Reserved**, **Available** (= On hand −
   Reserved), **Avg cost**, **Stock value**, and a status: Out of stock /
   Low stock / In stock.
3. Every stock change is a typed movement with quantity, resulting balance,
   unit cost, value, a reference and a note.
4. Stock Opname page: count, post, adjust.

## Non-goals

- Suppliers, Purchase Orders and Goods Receipts (Purchasing stage). Manual
  Stock in stays the way stock arrives until then; its optional reference
  text holds a supplier invoice number.
- Multiple warehouses or bin locations (one shop, one stock).
- FIFO or other costing methods; taxes; accounting journal entries.
- Lots, serial numbers, expiry dates.

## Anti-goals

- Stock that silently drifts from reality: every number on screen must be
  explainable from the movements and reservations.
- Blocking a wristband from being saved because the warehouse is short
  (the shortage is shown, not enforced, until something is printed).
- Changing printed history: past export runs are not re-costed or
  re-consumed.

## Constraints

- Applied migration steps never change; new steps only. The user's real
  database has **no stock movements and no wristband allocations** (checked
  read-only on 2026-11-28), and its three Material items are already in
  `sheet`, so the switch converts no data. Other databases (scratch, older
  backups) may hold both; the migration must still be valid there (see
  Migration).
- Modules don't read each other's tables: the composition root
  (`src-tauri/src/workflows`) combines Projects, Exports and Inventory.
- No `i64`/`u64` across IPC (specta → bigint); quantities and money cross as
  `f64` or strings, as the DTO module's header says.
- No test files in the repo; verification by scratch scripts and the app.
- Every UI string in EN and ID (`lib/i18n`).

## Approaches considered (for when material leaves stock)

|                | Reserve        | Consume                                   | Trade-off                                               |
| -------------- | -------------- | ----------------------------------------- | ------------------------------------------------------- |
| **A (picked)** | wristband save | Generate, per printed sheet; reprints too | Matches reality; needs On hand / Reserved / Available   |
| B              | —              | wristband save, ceil(qty/30)              | Simplest; stock leaves before printing; reprints manual |
| C              | —              | Generate only                             | Simple; committed stock invisible                       |

## Design

### Quantities and money

- Quantities are stored as **integer thousandths** (`qty_milli`, 1 sheet = 1000) and shown with up to 3 decimals. Each UOM says whether it allows
  decimals: `pcs`, `sheet`, `pack`, `roll` whole numbers only; new UOMs
  `m`, `l`, `kg` allow 3 decimals. Input that breaks the item's rule is
  refused with a field message.
- Money is stored as **integer sen** (Rupiah × 100), shown as `Rp` with the
  UI language's grouping and up to 2 decimals.

### Item fields (additions)

- **Code**: required, 1–20 characters, unique ignoring case. The Add dialog
  proposes the next free `ITM-0001`-style code; the user may change it.
- **Minimum stock** (optional, default 0, same decimal rule as the UOM).
- **Avg cost** and **Stock value**: read-only, kept by movements.

Status: Available ≤ 0 → Out of stock; Available ≤ Minimum stock (and
Minimum > 0) → Low stock; else In stock.

### Costing (moving average)

The item keeps `on_hand_milli` and `value_sen` (via its newest movement).

- **In** with unit cost `c` (required, may be 0): value += qty × c;
  on hand += qty. Avg cost = value / on hand (shown rounded to the sen).
- **Out / Production / negative Opname**: value −= round(qty × avg); when
  on hand reaches 0, value is set to 0 (no residue).
- **Positive Opname**: valued at the current avg cost (at 0 if the item has
  no cost yet).

Each movement stores its unit cost and value so history and later reports
need no recomputation.

### Movements

Table rebuilt with: `type` (`in`, `out`, `opname`, `production`), `qty_milli`
(signed), `balance_after_milli`, `unit_cost_sen`, `value_sen` (signed),
`value_after_sen`, `reference` (≤ 60 chars, display text), `ref_kind` +
`ref_id` (nullable; set for `production` → wristband id, `opname` → opname
id; Purchasing/Sales fill their own later), `note`, `recorded_at_ms`.
Stock never goes below zero; a change that would is refused and nothing is
saved.

Stock history page gains Type, Reference, Unit cost and Value columns and a
type filter.

### Reservations (approach A)

A wristband whose material is an Inventory Material item stocked in
`sheet` (Material category or a subcategory) **reserves the sheets its next
prints will use** — the way Exports actually plans them:

- **Not locked** (never generated, or unlocked since): the next Generate
  prints every row, so `reserved = ceil(quantity / 30)`.
- **Locked** (printed): new rows always start a new sheet ("New rows only"
  continues at `last_sheet + 1`), so
  `reserved = ceil((quantity − last_printed_row) / 30)`, where
  `last_printed_row` is the last row of the printed layout (Exports'
  `last_printed`). 0 when nothing is left to print.

So the reservation shrinks as the wristband is printed, grows when rows are
added, returns to the full need after Unlock, moves to another item when the
material changes, and disappears when the wristband is deleted.

- Stored per wristband in `inventory_reservations (wristband_id PK, item_id,
sheets_milli)`; the composition root recomputes a wristband's row with
  the rule above whenever its material, quantity, lock or runs change
  (create, update, data import/append/resize, Generate, Unlock, delete,
  project import) — inside the same transaction, through one workflow
  helper used by every call site.
- **Sheet items only.** Reservations and production movements apply only
  to Material items whose UOM is `sheet` (30 wristbands per sheet). A
  Material item in another UOM is listed but has no stock effect; the
  wristband form says "Not stocked in sheets".
- **Renaming or moving a reserved item is refused** (wristbands refer to
  their material by name): an item with reservations can't be renamed, and
  it or its category can't leave Material, while any reservation points to
  it. The message names how many wristbands use it.
- The old `inventory_wristband_allocations` table and the "untracked"
  concept go away: every wristband with an Inventory material reserves by
  the rule (imported ones too: they have no runs on this PC, so they reserve
  their whole need).
- Reservations never move On hand and make no movements.
- A reservation may exceed Available: the item then shows a negative
  Available and Low/Out of stock; the wristband form says
  "Needs N sheets · Available M" and warns when short. Saving is allowed.

### Consumption (Generate)

When a Generate run is recorded (same transaction as `Exports::record`),
the material item gets a `production` movement of **the run's sheet count**
(`last_sheet − first_sheet + 1`), reference
`<Project> · <Wristband> · PAGE. a–b` (the sheets as their own "PAGE. n"
labels name them, the same in every UI language; names shortened to fit
60 characters), valued at avg cost; then the
wristband's reservation is recomputed. This applies to All rows, New rows
only and Reprint runs alike (a repeated All rows run prints the sheets
again, so it consumes again).

If On hand is less than the run's sheets, Generate is **refused** (user
decision; Reprint included), with a message naming the item, the sheets
needed and On hand, and a link to Inventory. The check runs before the PDF
is built (no file written) and again inside the transaction that records
the run (stock may have changed meanwhile; the `.part` files are then
removed as on any recording failure).

A wristband whose material is not an Inventory item generates without any
stock effect (as today).

### Stock Opname

- `inventory_opnames (id, number, status draft|posted, note, created_at_ms,
posted_at_ms)`, `inventory_opname_lines (opname_id, item_id,
counted_milli, system_milli NULL until posted)`. Number `OPN-YYYY-NNNN`,
  per calendar year.
- `/stock-opname`: list of opnames (number, date, status, items counted,
  difference value) and **New opname**.
- An opname page lists every item (filter by category) with On hand and a
  Counted input; blank means "not counted" (no line). **Save draft** keeps
  it editable; **Post** snapshots each counted item's system quantity, makes
  one `opname` movement per difference (reference = the opname number), and
  locks the document. A draft can be deleted; a posted one cannot.
- Reservations don't affect an opname (it counts On hand).

### Inventory page

Columns: Code, Item, Category, On hand, Reserved, Available, UOM, Avg cost,
Stock value, Status, actions. Category views and filter as today (filter
matches code too). Item dialog gains Code and Minimum stock. Stock in
dialog: quantity, unit cost, reference, note. Stock out: quantity,
reference, note.

### Wristband form

Under Material/Quantity: "Needs N sheets (30 per sheet) · Available M" for
the chosen material, with a warning tone when N > M. N is the wristband's
own reservation after the save (unprinted sheets), not the full need.

### Migration (inventory steps 10+)

1. Items: add `code` (backfilled `ITM-0001…` by `created_at_ms`, then id),
   `min_stock_milli` (0), and a unique index on the code key.
2. Movements: rebuild into the new shape; existing rows become `in`/`out`
   by sign, quantities × 1000, cost and value 0, reference = old note.
3. Reservations: create `inventory_reservations`; drop
   `inventory_wristband_allocations` **after** the composition root has
   recomputed reservations at the next startup (a startup pass recomputes
   every wristband's reservation from the rule, the same way
   `cascade::remove_orphan_runs` runs at startup). Existing allocations'
   on-hand effects stay in the movement history as they are; they are not
   reversed. (On the user's real database there are none.)
4. Opname tables.

### When Generate's files never appear

The run, its lock and the Production movement are recorded before the
`.part` files are moved into place (printed codes are never left
unlocked). If that move fails, nothing was printed: the sheets go back as a
positive Production movement at exactly the value they left with, and the
run stays (generating again writes the same output and takes them again).

## Builder check

A fresh reviewer read this design (2026-11-28). The user answered the one
question that was theirs (short stock refuses Generate); the reservation
rule, sheet-only stock effect and the rename/move refusal above are my
calls from that check.

## Left to the builder

- Exact column widths, dialog layouts, filters' look; the opname editor's
  layout (table vs. cards).
- Message keys and wording (EN/ID), following the existing glossary.
- Whether reservation recompute lives in one workflow helper used by every
  call site (recommended) or per call site.
