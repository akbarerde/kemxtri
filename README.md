# KEMXTRI

KEMXTRI has two Windows desktop apps and a central server. **KEMXTRI Console** (`apps/native/console`) is the ERP: inventory, partners, sales, purchasing, finance, reports and organizer prices, for the whole team at once. **KEMXTRI Studio** (`apps/native/studio`) is where wristbands are made: import artwork, generate or import QR codes and sequential numbers, and export print-ready PDF sheets. Both are built with [Tauri 2](https://tauri.app), a [TanStack Router](https://tanstack.com/router) frontend, and a Rust backend organized as a modular monolith, in a pnpm + Turborepo monorepo.

The web workspace has four TanStack Start apps. **Main** is the public ticket marketplace. **Organizer** has bilingual public pages, verified organizer accounts, billing profiles and a wristband price calculator. An Owner publishes prices in Console under **Sales → Organizer Prices**. **Auth** and **Team** have web entry points for the upcoming identity and event operations workflows. [Deployment](docs/runbooks/PRODUCTION-DEPLOYMENT.md)

![Tauri](https://img.shields.io/badge/Tauri-2-24C8D8?logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-6-3178C6?logo=typescript&logoColor=white)
![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)
![Tailwind CSS](https://img.shields.io/badge/Tailwind_CSS-4-06B6D4?logo=tailwindcss&logoColor=white)
![pnpm](https://img.shields.io/badge/pnpm-11-F69220?logo=pnpm&logoColor=white)

The product and architecture documents are indexed in [docs/README.md](docs/README.md) and [KEMXTRI.md](KEMXTRI.md); the reference PDFs the sheet layout was measured from are in [docs/reference/](docs/reference/). The early design specs and implementation plans (`docs/superpowers/`) were removed from the tree in R-01 and remain in git history.

## Tech stack

| Area          | Tools                                                                                                                                  |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Desktop shell | [Tauri 2](https://tauri.app) (WebView2 on Windows)                                                                                     |
| Frontend      | [TanStack Router](https://tanstack.com/router) (file-based routing) and [TanStack Query](https://tanstack.com/query), React 19, Vite 8 |
| Backend       | Rust (edition 2024): `kernel`, module crates, and the `src-tauri` composition root; SQLite via `rusqlite`                              |
| Print engine  | `pdf-writer` and `hayro-write` (PDF output), `hayro` (preview raster), `skrifa` (glyph outlines), `qrcode`                             |
| IPC           | [tauri-specta](https://github.com/specta-rs/tauri-specta) generates typed TypeScript bindings from Rust commands                       |
| UI            | [shadcn/ui](https://ui.shadcn.com) (`base-nova` style) on [Base UI](https://base-ui.com); app shell from the `dashboard-01` block      |
| Styling       | Tailwind CSS v4 (CSS-first config), `tw-animate-css`, `class-variance-authority`                                                       |
| Icons & fonts | [Tabler Icons](https://tabler.io/icons); Geist, Geist Mono, and Bricolage Grotesque (self-hosted)                                      |
| Tooling       | pnpm workspaces, Turborepo, TypeScript (strict), ESLint (TanStack config), Prettier, Clippy, rustfmt                                   |

## Getting started

### Prerequisites

- **Windows 10/11** with **WebView2** (preinstalled on Windows 11)
- **Rust** ≥ 1.92 with the MSVC toolchain (`rustup default stable-msvc`) and the Visual Studio C++ Build Tools
- **Node.js** ≥ 22.13 (required by pnpm 11)
- **pnpm** 11 (the exact version is pinned in `package.json` via `packageManager`; run `corepack enable` to use it automatically)

### Install and run

```bash
pnpm install
pnpm tauri dev
```

`pnpm tauri dev` starts Console on port 3004. See [Core local development](services/core/api/README.md#local-development) to start PostgreSQL, Core API, Core Worker and all four web apps.

## Platform

Core API and Core Worker run independently alongside the web and desktop apps.

| Part | Where | What it is |
| --- | --- | --- |
| **Core API** | `services/core/api` | Axum service for ERP, Studio directory, accounts and Organizer. It currently also serves the Main and Organizer static builds and runs scheduled maintenance. |
| **Core Worker** | `services/core/worker` | Private process with its own PostgreSQL connection. Background jobs are moved here in a later task. |
| **KEMXTRI Console** | `apps/native/console` | The ERP app (sales, purchasing, inventory, finance, reports). It keeps no business data on the PC and shows the last data it loaded while the server cannot be reached. |
| **KEMXTRI Studio** | `apps/native/studio` | The wristband app. Projects are checked out to one PC at a time and can be edited and printed offline within reserved stock. |

**Signing in and offline.** Both apps sign in with an internal account and ask the server for its API version at every start and every reconnect; when the server is newer than the app, the app shows "Update KEMXTRI …" and sends nothing. Offline, Console is read-only and Studio works on the projects it has checked out. Each app's Help page has the details.

**Backups.** The server dumps its database every night at 02:00 (Asia/Jakarta) together with a list of its files and keeps 14. An Owner's Console copies the newest pair and the files it lacks to `%APPDATA%\KEMXTRI Console\server-backups\` (Settings → Backups). Restoring is described in [docs/runbooks/PRODUCTION-DEPLOYMENT.md](docs/runbooks/PRODUCTION-DEPLOYMENT.md#backups-and-restore).

**Moving from the one-PC app.** `kemxtri-api import` copies a backup copy of the old `kemxtri.db` (and its artwork folder) into PostgreSQL and the file store, compares every table, stock figure, document total, trial balance, report and code count with the old data, and stops on any difference. The ordered steps, with placeholders for the VPS, the domain and the keys, are in [docs/runbooks/GO-LIVE.md](docs/runbooks/GO-LIVE.md). Build the installers with `pnpm console:build` and `pnpm studio:build`.

## Core server

The Core API (Axum, PostgreSQL 17) owns the shared accounts, the ERP modules (partners, inventory, sales, purchasing, finance, reports and the organizer price tables), the Studio directory and the central code registry. Console and Studio call it through one command per former local command and receive live change events; a generated TypeScript client (`pnpm api:client`) keeps both in step. Start PostgreSQL locally with `pnpm dev:db` (it reads `.env`; copy [.env.example](.env.example) first). Studio projects are shared: check one out while online, and select **Done editing** to publish your changes and release its lock. Studio Help covers offline work and code clashes. [Core local setup and API](services/core/api/README.md)

### Sign-in and roles

Console and Studio sign in to the server with an internal account (email and
password) and keep the session token in Windows Credential Manager (`KEMXTRI
Console`, `KEMXTRI Studio`); nothing else secret is stored on the PC. The server
address is a setting on the sign-in screen (**Server settings**); a development
build starts with `http://localhost:8080`, and a release build with the address
set in `KEMXTRI_SERVER_URL` when it is built. For local development the server
must answer for that address: set `ORGANIZER_ORIGIN` to it (the server picks the
site by the `Host` header), or point the apps at the dashboard's dev server.

An **Owner** can do everything. **Staff** can do everything except the settings
that move money or change who signs in: the chart of accounts, bank accounts and
opening balances, company details, publishing organizer prices, and Settings →
Users. Owners add people in **Settings → Users** (an invitation email carries a
set-password link; without a mail service the link is printed in the server log
on a local origin). Organizer, organizer staff and attendee accounts are refused
by both apps. Console shows the last data it loaded when the server can't be
reached and pauses changes until it reconnects. Studio can edit checked-out
projects offline and print within each wristband's last synced sheet allowance.
Reconnect to generate new UIDs, reserve a new number range, or take more stock.


### Build the installer

```bash
pnpm console:build
pnpm studio:build
```

These write `target\release\bundle\nsis\KEMXTRI Console_<version>_x64-setup.exe` and `KEMXTRI Studio_<version>_x64-setup.exe`; the version is the root `package.json`'s. A release build takes the server address from `KEMXTRI_SERVER_URL` when it is built. The installer is unsigned. It installs for the current Windows user, so it doesn't need administrator rights, and adds a Start menu shortcut. It carries the WebView2 bootstrapper: on a PC without WebView2 (rare on Windows 10, never on Windows 11), the installer downloads WebView2. Uninstalling keeps the data folder.

## Data, backups and logs

KEMXTRI Console keeps no business data on the PC: only its log, its settings file (`settings.json`: server address and device id) and a query cache in the webview, in `%APPDATA%\KEMXTRI Console`. Everything KEMXTRI Studio stores is in `%APPDATA%\KEMXTRI Studio` (it never opens `%APPDATA%\KEMXTRI`, where the old one-PC app kept its data):

| Path           | Contents                                                                                                                                                                                    |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `kemxtri.db`   | The SQLite database. Each module migrates its own tables at startup.                                                                                                                        |
| `assets\`      | Imported artwork (PDF, PNG or JPG, up to 5 MB). Each file is stored once, named by its SHA-256 and type, for example `<sha256>.pdf`. Files no artwork uses any more are deleted at startup. |
| `backups\`     | `KEMXTRI backup YYYY-MM-DD.zip`: made once a day at startup when there is data. The newest 14 are kept. Restores also leave a `… before restore ….zip` here.                                |
| `logs\`        | `kemxtri.log`: startup lines, failures and panics. Past 1 MB it moves to `kemxtri.old.log`.                                                                                                 |
| `kemxtri.lock` | Held while the app runs: a second launch hands over to the open window and never touches the data.                                                                                          |

A backup `.zip` holds `backup.json` (app version, time and schema version per module), a consistent snapshot of `kemxtri.db`, and `assets\`. Back up and restore from **Settings → Data & backups**, which shows the newest KEMXTRI backup in `backups\` (other zips there are ignored). A restore first backs up the current data. It refuses a file that isn't a KEMXTRI backup, or one made by a newer version. A backup from an older version is migrated up.

Artwork JPGs are decoded in full at import, so a damaged file is refused there. A JPG whose EXIF orientation turns or mirrors it is refused too, because it would print other than Windows shows it. Generate writes the PDF and the data file only after it has recorded the run and locked the codes.

**Reprints.** While a wristband is still locked from its last Generate, the Generate dialog offers **Reprint sheets** "PAGE. a" to "PAGE. b", exactly as printed: the latest "All rows" run and the "New rows only" runs after it decide which rows each PAGE holds. A reprint writes only the PDF (`<project>-<wristband> sheets a-b.pdf`), is logged as a run, and leaves the lock and "New rows only" as they are.

The icon bar at the foot of the sidebar switches between three tabs, which follow the page you are on: **Studio** (Dashboard, Projects, Registry, History, and Recent Projects: the five changed last), **ERP** (Sales, Purchasing, Inventory, Finance and Reports, each a menu that opens to its pages) and **Chat** ("Soon"); Help and Settings sit on the right of that bar. **Projects** lists every project, with a filter and Sort by: last updated, newest, oldest, name or most wristbands. **History** lists every Generate run on this PC, newest first; deleting a wristband or project removes its runs (codes it issued stay retired in the Registry). **Registry** shows the active, retired and total UIDs as cards and finds a code by any part of it, with its project, wristband and row; the search box has the focus when the page opens, so a scanner can type straight into it (Esc clears it). **Help** sums up the flow as a seven-step guide, what happens after printing, the sheet layout, canvas keys and where the data lives. **Settings** has General (language, theme), Data & backups and About (version, schema, log file).

The ERP is built in stages. **Customers** and **Suppliers** store names, contact people, phone numbers, email, addresses, cities, tax IDs (NPWP), payment terms, and notes. Each new record gets a proposed code (`CUS-0001` or `SUP-0001` onwards). Codes are editable and unique within each list, ignoring case. Use the All, Active, and Inactive views and the filter to find records. Row actions let you edit, activate, deactivate, or delete a record, and you can delete selected records together. Payment terms run from 0 (cash) to 365 days.

**Sales** follows Quotations → Sales Orders → Delivery Orders and Invoices → Payments Received. An order can reference an existing Studio project and wristbands. You can deliver or invoice it in parts, and it closes once every line is fully delivered and invoiced. Numbers use `QUO`, `SO`, `DO`, `INV` or `RCV` followed by the local year and a sequence (for example, `INV-2026-0001`). A deleted draft's number stays reserved. Each document can apply PPN at an editable rate, with 11% prefilled when enabled. Print quotations, delivery orders and invoices on A4 or save them as PDF through your system print dialog. Set the shop's print details under **Settings → Company**. KEMXTRI blocks deletion of a customer linked to a sales document. Deactivate the customer to keep its history while removing it from the picker.

**Purchasing.** Create a **Purchase Order** for an active supplier and pick items from Inventory. Print the order on A4, and use sent orders to create **Goods Receipts** and **Bills**. Receiving adds stock at its discounted value, excluding PPN. The print header uses **Settings → Company**. Voiding a receipt requires enough stock to reverse its original quantity and value. Bills track invoice numbers and due dates, and **Payments Made** reduce their outstanding balances. The order closes when all quantities have been received and billed. Suppliers and Inventory items referenced by purchasing documents are protected from deletion.

**Finance** keeps double-entry books in rupiah. The **Chart of Accounts** starts with an Indonesian small-business chart and shows posted balances. The **Journal** posts balanced manual entries and corrects posted entries by reversal. **Cash & Bank** records opening balances and transfers and shows account statements with a running balance. **Expenses** record payments with optional input VAT and a supplier.

**ERP Dashboard** is the ERP tab's home: this month's sales and net profit, cash and bank, receivables and payables with what is overdue, stock value, six months of revenue and costs from the books, and lists of overdue invoices, bills to pay and low stock. Its numbers come from the reports.

**Automatic journal entries.** Issued invoices post to Piutang Usaha, Penjualan and PPN Keluaran. Goods Receipts debit Persediaan (1-1400) and accrue Utang Pembelian Belum Ditagih (2-1110). Posted Bills clear that accrual and record Utang Usaha and PPN Masukan. Closing a purchase order clears any remaining accrual against Harga Pokok Penjualan (HPP). Payments Received and Payments Made settle receivables and payables through the selected cash or bank account, with Kas selected by default. Generate charges consumed sheets to HPP and reduces Persediaan. Failed output restores both. Manual Stock in (initial or found stock) posts against Ekuitas Saldo Awal; manual Stock out and Stock Opname differences post against HPP. Voiding a document reverses its original entry when one exists.

**Reports.** Open the Sales, Purchasing, Stock, Profit & Loss, or Balance Sheet reports from the ERP tab. Set a date range or a Balance Sheet date and print on A4 using the details in **Settings → Company**. In the Stock Report, **Post the difference** reconciles the current stock value with Persediaan against Ekuitas Saldo Awal. Use it to bring stock carried over from earlier versions into the books.

**Inventory** lists items by category with their code (proposed as `ITM-0001`, …), **On hand**, **Reserved**, **Available**, average cost and stock value, and an Out of stock, Low stock (at or below the item's minimum stock) or In stock status. Add categories in the **Categories** tab. Items in **Material** (initially Art Paper, LMO Paper and Tyvek® Paper) are offered in the wristband form.

Materials are stocked in **sheets**: one sheet holds 30 wristbands. Saving a wristband **reserves** the sheets its next Generate will print (Available drops, On hand stays): all its rows until it is printed, then only the rows added since, which start a new sheet; after Unlock, all of them again. **Generate** takes the sheets it prints from On hand (reprints too) and is refused when there are too few; the wristband form shows "Needs N sheets · Available M". **Stock in** records a receipt at its unit cost (the item keeps a moving-average cost), **Stock out** anything the app doesn't track, both with an optional reference. Quantities are whole numbers, except for m, l and kg (up to 3 decimals). **Stock history** lists every movement (Stock in, Stock out, Opname, Production) with its balance, cost, value and reference. **Stock Opname** counts the shelves: a numbered draft (`OPN-2026-0001`) of counted items, posted as one Opname movement per difference. A reserved item can't be renamed, change unit, leave Material or be deleted; an item with stock can't be deleted. The rules above are the specification.

**Language.** Settings → General switches the whole app between English (the default) and Bahasa Indonesia, including numbers and dates (10.000, 0,1 mm) and the backend's messages. The copy lives in `lib/i18n/{en,id}/` by area; `en` is the source of the keys and TypeScript checks that `id` has every one. The backend sends each message as a key into `lib/i18n/{en,id}/errors.ts` with the values of its slots (names and paths as written, numbers in the UI language's format, labels translated in turn), so **a new message in Rust needs its key in both catalogs**; a key the catalog lacks falls back to the backend's log text. Limits in a message (sizes, counts) are values from Rust, never written into the copy. Printed sheets, file names, data files and the log never depend on the language.

One project can move on its own as a `.kemxtri` file. Use **Export…** on the project page, and **Import…** on the Projects page. The file holds `project.json`, a `project.db` with only that project's rows (wristbands, artwork records, data, the code registry, lock, canvases and export runs), and its artwork files. Each module lists its per-project tables in `portable_tables()`.

An import keeps the project's IDs, so a reprint after an import is identical:

- A project that is already on this PC is replaced only after you confirm.
- The remains of a deleted project are replaced.
- Codes shared with another project on this PC raise a warning.
- The code registry is merged, never replaced: codes this PC issued after the file was made stay registered, retired.
- Replacing counts as deleting the project's wristbands here: their sheet reservations end. The file's wristbands reserve the sheets they still need to print on this PC (see Inventory above).
- The rows go in within one transaction.

If the app can't start, it shows the reason and the log path in a dialog. Data saved by a newer KEMXTRI Studio is refused rather than changed. Set `KEMXTRI_DATA_DIR` to use another data folder, for example to try something without touching the real data; that run also gets its own app identifier and keychain entry, so it never takes over or signs out the normal one.

## Scripts

Run from the repository root. Turborepo runs the JavaScript tasks across all workspaces; `lint` and `typecheck` depend on an empty `transit` task, so a change in a workspace's dependencies (`packages/ui/components`, the shared configs) invalidates their cache while they still run in parallel.

| Command             | Description                                                       |
| ------------------- | ----------------------------------------------------------------- |
| `pnpm tauri dev`    | Run KEMXTRI Console in development mode                           |
| `pnpm tauri build`  | Build the release app and its NSIS installer                      |
| `pnpm tauri:studio` | The same Tauri CLI for KEMXTRI Studio (`dev`, `build`)            |
| `pnpm dev`          | Start the dev servers (web 3000–3003, Console 3004, Studio 3005)  |
| `pnpm build`        | Build all workspaces for production                               |
| `pnpm typecheck`    | Type-check all workspaces with `tsc --noEmit`                     |
| `pnpm lint`         | Lint all workspaces with ESLint                                   |
| `pnpm format`       | Format code and config files with Prettier                        |
| `pnpm rust:lint`    | Run Clippy with warnings as errors and check rustfmt              |
| `pnpm format:check` | Check Prettier formatting of code and config files                |
| `pnpm bindings`     | Regenerate the typed IPC bindings from the Rust commands          |
| `pnpm organizer:types` | Regenerate the dashboard's TypeScript types from the shared Rust protocol |
| `pnpm dev:db`       | Start the local PostgreSQL 17 service                              |
| `pnpm api:client`   | Regenerate the RPC client (`packages/sdk/api-client/src/rpc/commands.gen.ts`) |
| `pnpm api:core`     | Regenerate the OpenAPI contract and its TypeScript client         |
| `pnpm dev:api`      | Run the Core API (`cargo run --locked -p kemxtri-api`)            |
| `pnpm dev:worker`   | Run the Core Worker (`cargo run --locked -p kemxtri-worker`)      |
| `pnpm prod:deploy`  | Deploy the current commit to the configured VPS (see [runbook](docs/runbooks/PRODUCTION-DEPLOYMENT.md)) |
| `pnpm check`        | The full gate: typecheck, lint, build, format:check and rust:lint |

To run a script in a single workspace, use a filter with its package name (`@kemxtri/web-*`, `@kemxtri/native-*`, `@kemxtri/ui`, …), e.g. `pnpm --filter @kemxtri/native-console dev` or `pnpm --filter @kemxtri/ui typecheck`. The [justfile](justfile) lists the common commands. Old paths, crate names and commands from before the R-01 restructuring are mapped in [docs/architecture/R-01-PATH-MAP.md](docs/architecture/R-01-PATH-MAP.md).

### Typed IPC bindings

`apps/native/console/src/lib/ipc/bindings.ts` and `apps/native/studio/src/lib/ipc/bindings.ts` are generated from the Rust commands, their types and the constants they export (`CANVAS_LIMITS`: the canvas ranges, panel inset and element count, used by both the editor and the backend checks). Never edit it by hand: after changing a command, a DTO or an exported constant, run `pnpm bindings` (or `pnpm tauri dev`, whose debug build rewrites the file on startup) and commit the updated file.

## Project structure

The layout follows [KEMXTRI.md §5](KEMXTRI.md#5-monorepo-structure) and is the same tree as there. Directories exist only when they hold something.

```text
kemxtri/
├── apps/
│   ├── web/
│   │   ├── main/                 # @kemxtri/web-main: ticket marketplace (TanStack Start, port 3000)
│   │   ├── auth/                 # @kemxtri/web-auth: auth entry point (port 3001)
│   │   ├── organizer/            # @kemxtri/web-organizer: organizer site and price calculator (port 3002)
│   │   └── team/                 # @kemxtri/web-team: team entry point (port 3003)
│   └── native/
│       ├── console/              # @kemxtri/native-console: ERP and administration client (Tauri, port 3004)
│       │   ├── src/              #   React frontend: routes/, features/ (erp-dashboard, partners,
│       │   │                     #   inventory, sales, purchasing, finance, reports, organizer,
│       │   │                     #   verification, settings), components/, lib/ (ipc, i18n)
│       │   └── src-tauri/        #   crate kemxtri-console: commands, session, backups
│       ├── studio/               # @kemxtri/native-studio: wristband app (Tauri, port 3005)
│       │   ├── src/              #   React frontend: projects, artwork, dataset, canvas, generate,
│       │   │                     #   codes, history, sharing, sync, settings
│       │   └── src-tauri/        #   crate kemxtri-studio: commands/, workflows/, sync/, SQLite
│       └── shared/
│           └── desktop-session/  # crate kemxtri-desktop-session: keychain, device id, server URL
├── services/core/
│   ├── api/                      # crate kemxtri-api: Axum HTTP API (port 8080)
│   ├── worker/                   # crate kemxtri-worker: private background worker
│   ├── modules/                  # library crates kemxtri-<directory>
│   │   ├── activities/ organizer/ organizer-core/
│   │   ├── partners/ inventory/ sales/ purchasing/ finance/ studio-directory/    # ERP
│   │   └── production/ engine/ artwork/ dataset/ merge/ export/ projects/ project-file/
│   │                             # Studio production toolkit, shared with the Studio app
│   ├── platform/                 # crate kemxtri-postgres: transactions, module migrations
│   ├── shared-kernel/            # crate kemxtri-kernel: units, geometry, color, ids, clock
│   └── migrations/               # cross-module SQL migrations
├── packages/
│   ├── ui/components/            # @kemxtri/ui: shadcn/ui components, brand, design tokens
│   ├── sdk/api-client/           # @kemxtri/api-client: RPC client (.), OpenAPI client (./core)
│   ├── sdk/auth-client/          # @kemxtri/auth-client: web helpers (.), session UI (./session)
│   └── config/{eslint,typescript}/   # @kemxtri/eslint-config, @kemxtri/typescript-config
├── contracts/openapi/            # core.v1.json (generated by `pnpm api:core`)
├── infra/
│   ├── docker/                   # web.Dockerfile, PostgreSQL roles
│   ├── proxy/                    # Caddy configuration
│   └── deployment/               # prod, idp and rehearsal compose files and scripts
├── tests/
│   ├── contract/                 # contract, runtime and release checks, with fixtures
│   └── load/                     # load evaluation
├── docs/                         # architecture, adr, business, database, security, runbooks,
│                                 #   evidence, fixtures, reference (index: docs/README.md)
├── .github/workflows/            # CI
├── Cargo.toml  rust-toolchain.toml  rustfmt.toml  package.json  pnpm-workspace.yaml  turbo.json
├── compose.yaml  .env.example  justfile  .editorconfig
└── KEMXTRI.md  README.md  SECURITY.md  LICENSE
```

### Architecture rules

- `services/core/shared-kernel` (`kemxtri-kernel`) and each module's `domain` layer must stay pure: no IO, serialization, database, or framework crates, and no `kemxtri-engine`. Modules reach the engine through their `infrastructure` adapters (for example, the artwork module's PDF inspector).
- Module crates never depend on each other; the composition root (`src-tauri`) wires them together. Cross-module read models and use cases (the dashboard overview, previews, canvas checks, Generate, the wristband status, dataset commands that change the quantity, and delete cascades) live in `src-tauri/src/workflows/`.
- Each module owns its tables, prefixed with the module name (`projects_…`), and registers its migrations in `src-tauri/src/db.rs`.
- The frontend calls Tauri only through `src/lib/ipc/` (the generated bindings, plus `files.ts` for the file dialog and file drops and `window.ts` for the window buttons); ESLint rejects `@tauri-apps/api/core` imports elsewhere.
- These rules are checked in code review.

Unit and module integration tests live next to the code they cover (`tests/` of a crate, `apps/*/tests`); cross-system checks, fixtures and runners live in the root `tests/` and are the acceptance evidence for the tasks in [docs/business/TASKS.md](docs/business/TASKS.md).

## Design system

The UI is based on the shadcn/ui preset [`b3QwSmxns`](https://ui.shadcn.com/create?preset=b3QwSmxns): **Nova** style (compact), **Zinc** base with a **Lime** theme and charts, **Geist** font (Bricolage Grotesque for headings), **Tabler** icons, 10px base radius. `packages/ui/components` holds the shadcn/ui components the apps use; add others with the CLI when a screen needs them.

Read [docs/architecture/DESIGN.md](docs/architecture/DESIGN.md) before building UI. It covers color tokens, typography, spacing, component specs, dark mode, and accessibility rules.

### Using components

Import components, hooks, and utilities from the `@kemxtri/ui` package:

```tsx
import { Button } from "@kemxtri/ui/components/button"
import { cn } from "@kemxtri/ui/lib/utils"

export function SaveButton({ className }: { className?: string }) {
  return <Button className={cn("w-full", className)}>Save changes</Button>
}
```

### Adding or updating components

Target the UI package (`-c packages/ui/components`) when running the shadcn CLI:

```bash
pnpm dlx shadcn@latest add <component> -c packages/ui/components
```

Add **blocks** (for example `dashboard-01`) from `apps/native/console` instead; see [docs/architecture/DESIGN.md §15.1a](docs/architecture/DESIGN.md#151a-adding-blocks). The CLI writes dependency versions into `package.json`: move them to the `catalog:` in `pnpm-workspace.yaml` (ESLint's `pnpm/json-enforce-catalog` rejects anything else, and `--fix` moves it for you).

> [!IMPORTANT]
> Don't use `-c apps/native/console` for primitives. With that target, registry hooks such as `use-mobile` end up in the app, and the shared components import them through an app-only alias, which breaks `@kemxtri/ui`. See [docs/architecture/DESIGN.md §15](docs/architecture/DESIGN.md#15-workflow--code-rules) for details.

## Code style

- **Prettier:** no semicolons, double quotes, trailing commas (`es5`), 80-character lines. Tailwind classes are sorted automatically, including inside `cn()` and `cva()`.
- **ESLint:** `@tanstack/eslint-config` and `eslint-plugin-pnpm`, shared through [packages/config/eslint](packages/config/eslint/index.js); a workspace's `eslint.config.js` only adds its own rules.
- **TypeScript:** strict mode in every workspace.
- **UI copy and documentation:** English.

- **Generated components:** shadcn/ui files in `packages/ui/components` are kept identical to the registry, so two type-aware ESLint rules are relaxed for them in [packages/ui/components/eslint.config.js](packages/ui/components/eslint.config.js).

## Contributing

Contributions are limited to authorized team members and collaborators.

1. Create a feature branch from the default branch.
2. Follow [docs/architecture/DESIGN.md](docs/architecture/DESIGN.md) for any UI work.
3. Run `pnpm check` before every commit and pull request: it runs typecheck, lint, build, format:check and rust:lint, and all of them must pass.
4. Never edit a migration step once any app could have applied it (including a dev build on real data); add a new step instead.
5. Add tests, fixtures and runners only as acceptance evidence for a task in [docs/business/TASKS.md](docs/business/TASKS.md), next to the code or under `tests/`; keep the monorepo free of throwaway files.
6. Every dependency version lives once, in the `catalog:` of `pnpm-workspace.yaml`; `package.json` files say `"catalog:"`. TypeScript options live in `@kemxtri/typescript-config`, and each workspace's `tsconfig.json` extends it. Workspace crates and external crates are declared once in the root `Cargo.toml` (`[workspace.dependencies]`); crates say `.workspace = true`.
7. Write commit messages using [Conventional Commits](https://www.conventionalcommits.org) (`feat:`, `fix:`, `docs:`, …).

## Security

Please don't report vulnerabilities in public issues. Use the repository's **Security** tab → **Report a vulnerability**, as described in [SECURITY.md](SECURITY.md).

## License

Copyright © 2026 KEMXTRI. All rights reserved.

This is proprietary software; see [LICENSE](LICENSE). Third-party components remain under their own licenses.
