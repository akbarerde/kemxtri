# Customers and Suppliers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Working Customers and Suppliers pages backed by a new `kemxtri-partners` module.

**Architecture:** One crate owns one table (`partners_partners`, a `kind` column) and a `Partners` facade; the Tauri composition root registers its migrations and exposes commands; one React feature folder renders both pages by `kind`.

**Tech Stack:** Rust (rusqlite, serde, specta, thiserror), Tauri 2 + tauri-specta, React 19, TanStack Router/Query/Table/Form, zod, `@workspace/ui`, `lib/i18n`.

**Spec:** `docs/superpowers/specs/2026-11-29-customers-suppliers-design.md`

## Global Constraints

- No `*.test.*`, test crates, `#[cfg(test)]` or test tooling in the repo. Verify with `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --filter console typecheck`, `pnpm --filter console lint`, scratch scripts outside the repo, and the app via CDP on a scratch data folder.
- Never run checks against the real data folder `%APPDATA%\KEMXTRI`: launch the debug exe with `KEMXTRI_DATA_DIR=<scratch>` and `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` next to `vite --port 3000 --strictPort`.
- Module rule: every table name starts with the module name (`partners_`); crates never read other modules' tables.
- DTOs: no `i64`/`u64` (specta exports bigint); timestamps `f64`, ids `String`.
- Every UI string in `lib/i18n/en/*.ts` and `lib/i18n/id/*.ts` (ID file typed `Messages<typeof en>`); every Rust message key in en+id `errors.ts`.
- Design tokens only, no raw Tailwind colors. Brand is written KEMXTRI.
- Bash heredocs collapse backslashes: write files containing `\` (regexes) with the Write tool or Python `chr(92)`.
- Code proposal: `CUS-0001` / `SUP-0001`, the number after the highest code of that prefix, 4 digits at least.
- Field limits: code 1–20, name 1–80, contact 0–60, phone 0–30, email 0–80 (one `@` with text both sides when not empty), address 0–240, city 0–60, tax_id 0–30, payment terms 0–365 days, notes 0–500.
- Gate: `pnpm check` at the repo root must be green before merging.

## Review Focus

- Codes compare case-insensitively per kind: `cus-0001` clashes with `CUS-0001` for customers, but a supplier may use `CUS-0001`.
- Editing a partner keeps its own code without a duplicate error.
- An email of only spaces is "empty" (allowed); `a@` or `@b` is refused.
- Payment terms typed as `30` show "30 days"; `0` shows "Cash"; `366` or `-1` refused.
- Bulk delete is all or nothing on error; ids already gone are skipped silently.

---

### Task 1: The `kemxtri-partners` crate

**Files:**

- Create: `crates/modules/partners/Cargo.toml` (copy `crates/modules/inventory/Cargo.toml`, rename, same dependencies)
- Create: `crates/modules/partners/src/{lib.rs, domain/mod.rs, application/{mod,dto,error,facade}.rs, infrastructure/{mod,migrations,sqlite}.rs}`
- Modify: root `Cargo.toml` (`members` + `[workspace.dependencies] kemxtri-partners = { path = "crates/modules/partners" }`)

**Interfaces (produces):**

- `pub const MODULE: &str = "partners"`; `pub fn migrations() -> &'static [(u32, &'static str)]` — step 1 creates `partners_partners` with the spec's columns, `code_key`, `name_key`, `CHECK (kind IN ('customer','supplier'))`, `CHECK (payment_terms_days BETWEEN 0 AND 365)`, `active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1))`, and `UNIQUE INDEX partners_by_code ON partners_partners(kind, code_key)`.
- `#[derive(Serialize, Deserialize, Type, Clone, Copy, PartialEq, Eq, Debug)] #[serde(rename_all = "camelCase")] pub enum PartnerKind { Customer, Supplier }`
- `pub struct PartnerInput { code, name, contact_person, phone, email, address, city, tax_id: String, payment_terms_days: u32, notes: String }` (camelCase serde).
- `pub struct PartnerDto { id, kind: PartnerKind, code, name, contact_person, phone, email, address, city, tax_id, payment_terms_days: u32, notes, active: bool, created_at_ms: f64, updated_at_ms: f64 }`.
- `pub enum PartnersError { Invalid { field: &'static str, message: Message }, DuplicateCode { code: String }, NotFound { id: String }, Storage(String) }` with `message()` keys `error.partners.duplicateCode {code}`, `error.partners.invalidEmail {field}`, `error.partners.paymentTerms`, and the shared `error.required`/`error.tooLong`/`error.notFound`.
- `pub struct Partners<'a>` with `new(conn, clock)`, `list(kind) -> Result<Vec<PartnerDto>>` (by `name_key`, then code), `get(id)`, `next_code(kind) -> Result<String>`, `add(kind, PartnerInput) -> Result<PartnerDto>`, `update(id, PartnerInput) -> Result<PartnerDto>`, `set_active(id, bool) -> Result<PartnerDto>`, `delete(ids: &[String]) -> Result<()>` (one savepoint; unknown ids skipped). Savepoint helper as in `crates/modules/inventory/src/infrastructure/sqlite.rs::atomically`.

- [ ] **Step 1:** Implement the crate following the inventory crate's layering (pure `domain` validation helpers: bounded text, optional text, email shape, terms range).
- [ ] **Step 2:** `cargo clippy -p kemxtri-partners --all-targets -- -D warnings`. Expected: clean.
- [ ] **Step 3:** Scratch check (scratchpad, not committed): run step 1's SQL on an in-memory SQLite with Python, insert `CUS-0001` twice with different case for `customer` → second fails on the unique index; same code for `supplier` → succeeds.
- [ ] **Step 4:** Commit `feat(partners): customers and suppliers module`.

### Task 2: Composition root and bindings

**Files:**

- Modify: `apps/native/console/src-tauri/Cargo.toml`, `src-tauri/src/db.rs` (`all_migrations()` entry after inventory), `src-tauri/src/error.rs` (`impl From<PartnersError> for CommandError`: Invalid → Validation{field}, DuplicateCode → Conflict{field:"code"}, NotFound → NotFound, Storage → Database), `src-tauri/src/commands/mod.rs` + new `commands/partners.rs`, `src-tauri/src/ipc.rs`
- Modify: `apps/native/console/src/lib/i18n/{en,id}/errors.ts` (new keys + `error.label.*` for code/contactPerson/phone/email/address/city/taxId/paymentTerms/notes)
- Regenerate: `pnpm bindings` → `src/lib/ipc/bindings.ts`

**Interfaces (produces, IPC):** `list_partners(kind)`, `next_partner_code(kind)`, `add_partner(kind, input)`, `update_partner(id, input)`, `set_partner_active(id, active)`, `delete_partners(ids)` — all `async`, using a `with_partners` helper like `commands/inventory.rs::with_inventory`.

- [ ] **Step 1:** Wire as above; `cargo clippy --workspace --all-targets -- -D warnings`. Expected: clean.
- [ ] **Step 2:** `pnpm bindings`. Expected: `bindings.ts` gains `listPartners`, `PartnerDto`, `PartnerKind`.
- [ ] **Step 3:** Commit `feat(partners): commands and bindings`.

### Task 3: Pages

**Files:**

- Create: `apps/native/console/src/features/partners/{queries.ts, partners-table.tsx, partner-dialog.tsx, schemas.ts, partners-page.tsx}`
- Create: `apps/native/console/src/lib/i18n/{en,id}/partners.ts`; register in `lib/i18n/en.ts` and `id.ts`
- Modify: `src/routes/customers.tsx`, create `src/routes/suppliers.tsx` replacing its Soon page (both render `<PartnersPage kind=… />` with a loader `ensureQueryData(partnersQuery(kind))`)

**Interfaces:** `partnersQuery(kind)` key `["partners", kind]`; `nextPartnerCodeQuery(kind)` key `["partners", kind, "next-code"]` (`staleTime: 0, gcTime: 0`); mutations invalidate `["partners"]`.

- [ ] **Step 1:** Page per the spec's "Pages" section; reuse `src/components/data-table/*` (`DataTable`, `DataTablePagination`, `DataTableToolbar`, `DataTableViews`, `RowActions`, `selectColumn`, `DataTableColumnsMenu`) and the Inventory item dialog's form pattern (`src/features/inventory/item-dialog.tsx`).
- [ ] **Step 2:** `pnpm --filter console exec vite build` (regenerates `routeTree.gen.ts`), then typecheck + lint. Expected: clean.
- [ ] **Step 3:** CDP on scratch data: add `CUS-0001` "Toko Maju" (terms 30), add a second customer with code `cus-0001` → Code field shows the duplicate error; add supplier `CUS-0001` → allowed; deactivate → Inactive view count 1; bulk delete two → gone. Screenshot both pages in dark and light. Remove the scratch partners afterwards.
- [ ] **Step 4:** Commit `feat(partners): Customers and Suppliers pages`.

### Task 4: Docs, gate, merge

- [ ] **Step 1:** `README.md` ERP paragraph: Customers and Suppliers work (fields, codes, active/inactive); ERP skeleton spec table rows Customers/Suppliers → Works.
- [ ] **Step 2:** `pnpm check` at the repo root. Expected: green.
- [ ] **Step 3:** Final whole-branch review (fresh reviewer), one fix pass, then merge into `master` (see the thread brief for how), restart the user's dev app.
