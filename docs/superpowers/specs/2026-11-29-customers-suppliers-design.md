# Customers and Suppliers — design

Date: 2026-11-29 · Stage 1 of [2026-11-28-erp-skeleton-design.md](2026-11-28-erp-skeleton-design.md)

## Intent

The ERP's master data. Every later document points at one of these:
Quotations, Sales Orders, Delivery Orders, Invoices and Payments Received
at a **customer**; Purchase Orders, Goods Receipts, Bills and Payments Made
at a **supplier**. The user said "Lanjutkan, buat plan nya" without
answering field-level questions, so every detail below is my call, chosen
for a small Indonesian print shop and kept easy to extend.

## Goals

- `/customers` and `/suppliers` replace their "Soon" pages with working
  lists: add, edit, deactivate/reactivate, delete, filter, views.
- One record shape for both, so later stages reuse one picker.

## Non-goals

- Price lists, credit limits, multiple addresses/contacts per partner,
  a partner's documents or balances (they come with Sales/Purchasing).
- Import/export (CSV/XLSX), merging duplicates.
- Linking customers to Studio projects (decided in the Sales stage).

## Anti-goals

- Losing history: once later documents refer to a partner, it must stay
  readable. Hence **Active/Inactive** instead of deleting a partner in use
  (deletion stays allowed while nothing refers to it — in this stage,
  always).
- Two partners with the same code.

## Decided (my calls)

### Module

New crate `crates/modules/partners` (`kemxtri-partners`, module name
`partners`), registered like `kemxtri-inventory`: workspace member and
dependency, `src-tauri` dependency, `db.rs` `all_migrations()`, commands in
`src-tauri/src/commands/partners.rs`, `error.rs` mapping, `ipc.rs`
registration, `pnpm bindings`. Partners belong to the PC, not to a project:
no portable tables (backups carry them).

### Data

One table `partners_partners` (module prefix rule), one row per partner:

| Column                           | Rule                                                                                                                                 |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `id`                             | UUID (kernel `define_id!`)                                                                                                           |
| `kind`                           | `customer` or `supplier`                                                                                                             |
| `code`                           | 1–20 chars, unique **per kind** ignoring case (`code_key`); proposed `CUS-0001` / `SUP-0001` (next after the highest of that prefix) |
| `name`                           | 1–80 chars, required (company or person)                                                                                             |
| `contact_person`                 | 0–60                                                                                                                                 |
| `phone`                          | 0–30 (free text: "0812-…", "+62 …")                                                                                                  |
| `email`                          | 0–80; when not empty must contain one `@` with text on both sides                                                                    |
| `address`                        | 0–240, multi-line                                                                                                                    |
| `city`                           | 0–60                                                                                                                                 |
| `tax_id`                         | 0–30 (NPWP; free text, no checksum)                                                                                                  |
| `payment_terms_days`             | 0–365, default 0 (0 = cash / due on receipt)                                                                                         |
| `notes`                          | 0–500                                                                                                                                |
| `active`                         | boolean, default true                                                                                                                |
| `created_at_ms`, `updated_at_ms` | integers                                                                                                                             |

Names need not be unique (two shops can share a name); codes must.

### Use cases (facade `Partners`)

`list(kind) -> Vec<PartnerDto>` (by name ignoring case), `get(id)`,
`next_code(kind) -> String`, `add(kind, PartnerInput)`, `update(id,
PartnerInput)` (kind never changes), `set_active(id, bool)`,
`delete(ids)` (all or nothing). Errors: `Invalid {field, message}`
(empty/too long/bad email/terms out of range), `DuplicateCode {code}`,
`NotFound`, `Storage`. Every message is a key in en+id `errors.ts`.

### Pages

`/customers` and `/suppliers` share one feature folder
`src/features/partners/` with a `kind` prop:

- Header (title from the sidebar label, one-line description), **Add
  Customer / Add Supplier** button.
- Table (the existing `DataTable` kit): Code, Name (with contact person
  under it), Phone, Email, City, Payment terms ("Cash" for 0, else
  "{n} days"), Status badge (Active / Inactive), row actions (Edit…,
  Deactivate/Activate, Delete).
- Views: All / Active / Inactive with counts; filter matches code, name,
  contact, phone, email, city.
- Selection with bulk Delete (confirm dialog).
- Add/Edit dialog (TanStack Form + zod like the Inventory item dialog):
  Code (prefilled from `next_code`), Name, Contact person, Phone, Email,
  Address (textarea), City, Tax ID (NPWP), Payment terms (days), Notes.
  Server field errors show under their field.
- Empty state with the Add button.

Labels: EN "Customers"/"Suppliers" (already in the sidebar), ID
"Pelanggan"/"Pemasok"; every new string in `lib/i18n/{en,id}/partners.ts`.

## Constraints

- No test files or test tooling in the repo; verify with clippy, typecheck,
  lint, scratch scripts and the app on a scratch `KEMXTRI_DATA_DIR`.
- Never change an applied migration; this module starts at step 1.
- No `i64`/`u64` in DTOs (specta → bigint); numbers as `u32`/`f64`.
- Design tokens only (no raw Tailwind colors); brand written KEMXTRI.

## Left to the builder

Column widths, dialog layout (two columns on wide screens is fine), exact
wording within the glossary, file split inside the feature folder.
