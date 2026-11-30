# KEMXTRI platform and central hub — design

Date: 2026-11-30 · Amends
[2026-11-30-organizer-portal-design.md](2026-11-30-organizer-portal-design.md)
("Console stays a one-PC app and connects out to the portal") and the
"one PC, local SQLite" decision of
[2026-11-23-wristband-vdp-design.md](2026-11-23-wristband-vdp-design.md).

This document has two parts:

- **Part A — the platform**: the four apps and the decisions that shape all of
  them. Projects 2–4 (ordering, tickets + POS, gate) get their own design
  documents later; Part A is their brief.
- **Part B — project 1, the hub**: the central server and the split of the
  desktop app into Console and Studio. This is what gets planned and built
  next.

## Intent

KEMXTRI is moving from one PC to a team: many internal users on many devices,
organizers on the web, and the organizers' own staff at events. Every app
must see the same data at the same time. The shop also wants a second
product beyond printing: organizers sell their KEMXTRI wristbands as tickets
(online and at the venue) and control entry with them, and KEMXTRI earns a
fee on every sale.

Success for the platform: an organizer orders wristbands, sells them as
tickets online and at the venue, and lets people in at the gate. Each
wristband admits exactly one person once. The shop sees every order, stock
movement and payout in Console from any PC. Studio keeps printing even when
the shop's internet is down.

Success for the hub (project 1): two people on two PCs work in Console at
the same time and see each other's changes; Studio on a third PC prints
offline and its production shows up in stock and journals once it is online;
all of today's real data is on the server; the Organizer dashboard (portal
stage 1, renamed) runs on the same server and accounts.

## Decided by the user (2026-11-30)

| #   | Question                         | Decision                                                                                                                          |
| --- | -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Database for integrated apps     | **Architecture B**: a central server is the one source of truth for many users and devices.                                       |
| 2   | Apps                             | The desktop app splits into **Console** (ERP) and **Studio** (design and print). **Web** is for ordering and managing wristbands. |
| 3   | "Manage wristbands" on the web   | Organizers **sell wristbands through a POS** and **control entry with a Gate Access System**.                                     |
| 4   | How attendees get a wristband    | **Buy online and exchange the e-ticket for a wristband at the venue, or buy at the venue through the POS.**                       |
| 5   | POS payment methods              | **Cash and QRIS.**                                                                                                                |
| 6   | Gate rule                        | **One entry per wristband.**                                                                                                      |
| 7   | Bad signal at the venue          | **POS and gate keep working offline** and sync when the signal returns.                                                           |
| 8   | Where ticket money goes          | **Through KEMXTRI**, then paid out to the organizer.                                                                              |
| 9   | Two offline gates, one wristband | **Gate devices sync with each other over the venue's local Wi-Fi/hotspot** without internet.                                      |
| 10  | Revenue                          | **Platform fee 3.5% paid by the organizer** and **service fee 2.5% paid by the attendee**.                                        |
| 11  | Venue devices                    | Phones/tablets with the camera; because of decision 9 this became **an Android app built with Tauri** ("KEMXTRI Venue").          |
| 12  | Fees on POS sales                | **Same as online: 3.5% + 2.5%.** QRIS fees are taken automatically; fees on cash sales are deducted from the payout.              |
| 13  | Payout timing                    | **After the event, D+3.**                                                                                                         |
| 14  | Payment gateway cost             | **Added to the attendee's price** (ticket + 2.5% + the method's gateway fee).                                                     |
| 15  | Legal entity                     | **PT/CV with a company NPWP** — business accounts and payouts can be opened.                                                      |
| 16  | Attendee data per ticket         | **Name, email, ID type and ID number.**                                                                                           |
| 17  | Refunds                          | **Only when the event is cancelled.**                                                                                             |
| 18  | Users of Console and Studio      | **The internal KEMXTRI team** only.                                                                                               |
| 19  | Ticket quota                     | **Quota = the number of wristbands of that type ordered.** A ticket is bound to a wristband code at exchange or POS sale.         |
| 20  | Attendee accounts                | **Required** to buy tickets online.                                                                                               |
| 21  | Project order                    | **Hub → wristband ordering → tickets + POS → gate.**                                                                              |
| 22  | How to build the hub             | **Approach 1** below: ERP modules move to a Rust server on PostgreSQL; Console becomes an API client; Studio keeps a local store. |

The user saw and did not object to these proposals (they are my calls,
listed again under "My calls"): Midtrans for collection and Midtrans Iris
for payouts; ID numbers encrypted, shown masked and deleted 90 days after
the event; one account system for everyone; internal roles Owner and Staff
to start; Studio works offline, Console needs the server to change data and
shows the last data it saw while offline.

---

# Part A — the platform

```
Central server (Hostinger VPS)
  kemxtri-server  one Rust/Axum process: API, accounts,    ─┐
                  all business data, and both web          │ PostgreSQL
                  frontends (Organizer dashboard, Ticket   │ file store
                  Marketplace), chosen by Host             ─┘
     ▲            ▲              ▲                 ▲
  Console      Studio          browsers         Venue (Android)
  (Windows)    (Windows)       organizers,      organizer staff:
  internal:    internal:       attendees        POS, exchange, gate
  ERP, orders, design, data,                    offline + local sync
  payouts      print; offline
```

## The apps

| App     | Platform                 | Users                         | Does                                                                                                                            | Offline                                                   |
| ------- | ------------------------ | ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- |
| Console | Windows, Tauri           | Internal team                 | Inventory, partners, sales, purchasing, finance, reports, incoming web orders, price tables, payouts, organizer accounts        | Read-only view of the last data seen; changes need server |
| Studio  | Windows, Tauri           | Internal team (production)    | Projects, wristbands, artwork, datasets and codes, canvas, Generate/export PDF                                                  | Full, for projects it has checked out                     |
| Web     | Browser: two React apps served by `kemxtri-server` | Organizer dashboard (`apps/web/organizer`): organizers. Ticket Marketplace (`apps/web/main`): attendees, public | Dashboard: wristband ordering, events and ticket types, sales reports, balance and payouts. Marketplace: online ticket sales, attendee tickets | No |
| Venue   | Android, Tauri           | Organizer's event staff       | POS (cash, QRIS), e-ticket exchange, gate scanning                                                                              | Full, with device-to-device sync over local Wi-Fi         |

## Platform rules

- **One source of truth.** Only `kemxtri-server` writes to PostgreSQL,
  including accounts. Every app reads and writes through its API.
  TypeScript runs only in browsers and the Tauri webviews; there is no
  TypeScript server. No app opens another app's database.
- **Business logic stays in Rust.** The pure crates
  (`kemxtri-engine`, `kemxtri-organizer-core`, module domain code) are shared by
  the server, Studio and Venue so a rule is written once.
- **Money is whole Rupiah** in integers (`BIGINT`), as today.
- **Every write is idempotent** with a client-made key, because offline apps
  retry.
- **Every change records who made it** (user id, device id).
- **Languages:** English and Bahasa Indonesia everywhere, as today.

## Money flow (projects 3–4, recorded here because it shapes the data)

- An attendee pays **ticket price + service fee 2.5% + the payment method's
  gateway fee**. The organizer's balance is credited with
  **ticket price − platform fee 3.5%**. KEMXTRI keeps both fees and pays the
  gateway fee from what the attendee paid for it.
- **POS QRIS** goes through KEMXTRI's Midtrans like online sales.
- **POS cash** stays with the organizer at the venue. The balance is debited
  with **3.5% + 2.5% of each cash sale**, deducted from the payout.
- **Payout** to the organizer's verified bank account via Midtrans Iris at
  **event end + 3 days**, after refunds for a cancelled event. A negative
  balance (cash-heavy events) becomes a receivable invoice in Console.
- Fees are rounded to whole Rupiah per transaction (rounding rule left to
  project 3's design).

## Tickets, wristbands and entry (projects 3–4)

- An **event** has **ticket types**. Each ticket type is linked to one
  wristband type of a paid wristband order. Its quota is that type's
  quantity. Online and POS sales share the quota.
- The **wristband codes** printed by Studio (QR + number) are registered on
  the server per wristband type. A code is `unsold` → `sold` (POS) or
  `bound` (exchange of an e-ticket) → `entered` (gate). A code enters once.
- **E-tickets** belong to attendee accounts. Each ticket has the holder's
  name, email, ID type and ID number. ID numbers are encrypted at rest,
  shown masked (`3171********0001`), and deleted 90 days after the event.
- **Venue offline:** before the event, Venue devices download the event's
  codes and tickets. Sales, exchanges and entries are recorded on the device
  with idempotent keys, shared with the other devices of the same event over
  the local network, and uploaded when internet returns. A second entry of
  the same code that slipped through (local network also down) is reported
  as a conflict, never silently accepted twice in the data.

## Accounts and roles

| Role             | Signs in to     | Can                                                                      |
| ---------------- | --------------- | ------------------------------------------------------------------------ |
| Owner (internal) | Console, Studio | Everything, including finance, payouts, users and price tables           |
| Staff (internal) | Console, Studio | Everything except finance settings, payouts, users and price tables      |
| Organizer        | Web             | Their orders, events, ticket types, sales, balance, payouts, venue staff |
| Organizer staff  | Venue           | POS / exchange / gate for the events they are assigned to                |
| Attendee         | Web             | Buy tickets, see their e-tickets                                         |

One user table (`accounts.users`, owned by `kemxtri-server`) holds
everyone; a user has one kind (internal, organizer, organizer staff,
attendee). Internal users are created by an Owner (no public sign-up).

---

# Part B — project 1: the hub

**Status** — Hub stages 1 and 2 are built and merged into `feat/hub`
(stage 2: the ERP crates run on PostgreSQL and the server serves their
commands). Hub stage 3 is built on `feat/hub-3-clients`, not merged yet: Console
is a client of the server (sign-in, live updates, offline view, users) and
Studio is its own app (`apps/native/studio`) that sends wristband facts and takes
sheets through `server_link`; Console and Studio are back in the Cargo workspace
and in `pnpm check`.

**Revision after stage 1 (user decisions, 2026-11-30).** This part and the
hub plans 2–6 were updated to match:

- **No separate backend.** One Rust process, `kemxtri-server` in
  `apps/web/main/services`, serves the RPC API, SSE, accounts, the Console
  sync routes and both built web frontends, choosing the site by `Host`.
  TypeScript is frontend only.
- **Accounts in Rust**, schema `accounts` (scrypt passwords, sessions,
  verification and reset links, Google sign-in). Better Auth is gone.
  `kemxtri-server create-owner` makes the first Owner.
- **Two web apps:** `apps/web/main` is the **Ticket Marketplace**
  (attendees), `apps/web/organizer` the **Organizer dashboard** (the former
  portal pages). Each site has its own origin, session cookie and account
  kind.
- **"Portal" is now "organizer"** in code, routes, error keys, topics and
  docs (`kemxtri-organizer-core`, Console module `kemxtri-organizer`,
  `/api/organizer/*`, topic `organizer`). Console's existing SQLite tables
  and module name stay `portal_*` / `"portal"` because they are in the real
  data.
- **Crates:** `crates/postgres` (`kemxtri-postgres`: pool, `Tx`, `run`,
  module migrations, shared `CommandError`) and `crates/organizer-core`.
- **Deploy:** `deploy/dev` (PostgreSQL 17 for development in Docker,
  `pnpm dev:db`) and `deploy/prod` (Caddy, `web` = the `kemxtri-server`
  image with both frontends, PostgreSQL; `pnpm prod:deploy`).
- The organizer data (profiles, price tables) is still in a SQLite file in
  `ORGANIZER_DATA_DIR`; stage 5 moves it to PostgreSQL.
- My call: the import tool is a `kemxtri-server import` subcommand, not a
  separate app.

## Goals

1. `kemxtri-server`: an Axum API on PostgreSQL that owns the ERP modules
   (inventory, partners, sales, purchasing, finance, reports) and the
   organizer data, with the same rules and results as today's Console.
2. **Console** becomes a client of that API: same screens, many users at
   once, live updates when another user changes something.
3. **Studio** becomes its own Windows app with the Studio modules (projects,
   wristbands, artwork, datasets, merge, canvas, Generate/export) on a local
   SQLite store, synced with the server, working offline.
4. One account system in `kemxtri-server`: internal users sign in to
   Console and Studio, organizers to the dashboard, attendees to the
   marketplace.
5. A one-time import of today's real data (`%APPDATA%\KEMXTRI\kemxtri.db`
   and its asset files) into the server and Studio, with a check that every
   total matches.
6. Nightly backups of PostgreSQL and the file store, kept 14 days on the VPS
   and copied to an Owner's PC.

## Non-goals (project 1)

- Tickets, POS, payouts, gate, the Venue app (projects 3–4).
- New wristband ordering features (project 2 — the revised portal stages 2–5).
- Finer roles than Owner/Staff.
- Offline editing in Console.
- macOS/Linux builds.
- Scaling past one VPS (one server process, one PostgreSQL).

## Anti-goals (failure even if it "works")

- **Any number changes in migration**: a stock balance, document total,
  journal balance or report figure that differs after import.
- **Two users can corrupt a document**: lost updates when two people edit
  the same Sales Order, or two documents with the same number.
- **Studio stops printing when the internet is down**, or offline production
  is lost or counted twice once it syncs.
- **Business rules forked**: the server and Studio computing the same thing
  (reservations, sheets, prices) with different code.
- **Console slower than today** for normal screens (lists under 300 ms on
  the shop's connection).
- **Secrets on the PCs**: database passwords or API keys stored by Console
  or Studio. They hold only a user session.

## Constraints

- Existing stack: Tauri 2, React 19, TanStack Router/Query/Form/Table,
  `@workspace/ui`, Rust 2024 (1.92), Axum 0.8, Docker Compose +
  Caddy on the Hostinger VPS, pnpm + Turborepo, `pnpm check` gate.
- No test files or test tooling in the repo (scratch checks only).
- Never touch the real data (`%APPDATA%\KEMXTRI`) except through the import,
  after a backup.
- Copy in English with Indonesian translations; KEMXTRI in caps.
- One VPS: PostgreSQL, `kemxtri-server` and Caddy share it. Size the VPS for
  that (at least 4 GB RAM recommended).

## Approaches

1. **ERP to a Rust server on PostgreSQL; Console as API client; Studio local
   with sync** — _chosen_. Reuses the Rust domain code; only storage is
   rewritten (async, PostgreSQL). Ready for many writers and ticket-sale
   peaks. Biggest cost: porting about 10,000 lines of module storage.
2. Move the modules to the server unchanged on SQLite, PostgreSQL later.
   Fastest now, but the large migration lands when tickets go on sale, and
   SQLite's single writer becomes the queue during a ticket rush.
3. A hosted backend (Supabase/PostgREST) with logic rewritten in
   TypeScript. Dropped: throws away tested Rust rules for stock, documents
   and journals.

## How it works

### Repository layout (after project 1)

```
apps/
  native/console     Tauri app: ERP screens, API client (was the combined app)
  native/studio      Tauri app: Studio screens + local store and sync (new)
  web/main           Ticket Marketplace (React SPA)
  web/main/services  kemxtri-server (Axum): API, accounts, sync, serves both
                     web apps; subcommands create-owner, device-token, import
  web/organizer      Organizer dashboard (React SPA)
crates/
  kernel, engine, organizer-core        pure, shared
  postgres                              pool, Tx, migrations, CommandError
  production                            pure Studio/ERP rules (sheets_to_reserve)
  modules/<erp module>                  domain + PostgreSQL storage
  modules/studio-directory              studio.* directory tables + DTOs
  modules/<studio module>               domain + SQLite storage (rusqlite, unchanged)
packages/
  ui, documents                         shared React
  api-client                            generated typed client (pnpm api:client)
```

ERP modules: inventory, partners, sales, purchasing, finance (+ reports,
organizer). Studio modules: projects, dataset, artwork, merge, export. The
module crates keep their domain code; each ERP crate's
`infrastructure/sqlite.rs` is replaced by `infrastructure/postgres.rs`.

### kemxtri-server

- Axum 0.8 + Tokio. PostgreSQL through the synchronous `postgres` crate
  with an `r2d2` pool; each command runs in `spawn_blocking` inside one
  transaction. The module facades stay synchronous, as they are today on
  rusqlite, so the port changes storage code, not use-case code.
- **The composition root moves here.** Today's cross-module workflows in
  `apps/native/console/src-tauri/src/workflows` (sales ↔ partners,
  ledger/auto-journal, reports, dashboard, organizer) become server services
  in `apps/web/main/services/src/services`.
  Each command runs in one PostgreSQL transaction, as each Tauri command ran
  in one SQLite transaction.
- **API shape:** JSON over HTTPS, `POST /api/v1/rpc/<command>` with the
  command's arguments as a JSON object — one command per current Tauri
  command, with the same name and arguments. The generated TypeScript
  client exposes them as `api.<command>(…)` with the signatures of today's
  `commands.<command>(…)`, so Console screens change an import, not their
  behaviour. Errors keep today's `CommandError` shape
  (`{ kind, message, text: { key, params } }`). Public reads (price list)
  are `GET` routes without auth.
- **Concurrency:** every editable record has a `version`. Saves send the
  version they loaded; a stale save returns 409 `error.conflict` and
  Console shows "Someone else changed this — reload". Document numbers come
  from the same per-series counters, taken inside the finalize transaction
  (row lock), so numbers never repeat.
- **Live updates:** a server-sent-events stream `/api/v1/events` tells
  clients which module topic changed (`{ "topic": "sales" }`);
  Console invalidates the matching TanStack Query keys.
- **Audit:** every write stores `changed_by` (user) and `device_id`.
- **Idempotency:** writes accept an `Idempotency-Key` header; repeats
  return the first result (used by Studio sync now and Venue later).
- The former portal engine is part of `kemxtri-server`; the Organizer
  dashboard calls its `/api/organizer/*` routes directly.

### Auth

- **Accounts are part of `kemxtri-server`** (schema `accounts`, built in
  stage 1). It is the one account system.
- Console and Studio sign in with email + password at
  `/api/auth/sign-in/email` without an `Origin`, receive a bearer token and
  keep it in the OS keychain (Windows Credential Manager). No database
  credentials on any PC. Stage 3 restricts native sign-in to internal
  accounts.
- Each RPC request's bearer token is looked up in `accounts.sessions`; the
  actor carries the user's kind and role.
- Internal users: created by an Owner in Console → Settings → Users
  (invitation email with a set-password link, reusing the reset-link
  mechanism). The first Owner is created with `kemxtri-server create-owner`.
- Browsers sign in on their own site with a per-site `HttpOnly` cookie.
  Portal stage 1 was never deployed, so there are no accounts to migrate.

### Console as an API client

- Keeps its React screens. The Tauri commands that touched SQLite are
  replaced by `packages/api-client` calls (generated types). The Rust side
  of Console shrinks to: keychain, printing/PDF helpers it still needs,
  file dialogs, and the backup copy.
- Studio screens, routes and commands are removed from Console.
- **Offline:** TanStack Query's cache is persisted locally, so lists and
  documents seen recently stay readable. All write buttons are disabled with
  a banner "Offline — changes are paused". No local queue of writes.
- The ERP dashboard, reports and print views read from the API.

### Studio as its own app

- New Tauri app `apps/native/studio` with the Studio screens moved from
  Console: Projects, wristbands, Artwork, Data/Codes, Canvas, Generate,
  History, and the material/sales facts it shows.
- **Local store:** SQLite in `%APPDATA%\KEMXTRI Studio` with the existing
  Studio module crates unchanged, plus asset files.
- **Projects are shared through the server, in two layers:**
  - a **project directory** in PostgreSQL (`studio.*` schema): project and
    wristband rows with the facts other apps need — name, customer, linked
    Sales Order, material, quantity, status, issued-code count, export run
    summaries (date, rows, sheets). Console's Sales links and dashboard read
    these rows;
  - the **project bundle**: the full Studio content (its SQLite rows for
    artwork, dataset, canvas, merge, export, plus asset files), stored as
    an opaque versioned file in the file store — today's `.kemxtri`
    project file format (`workflows/project_file.rs`) is the bundle.
    The Studio module crates stay on SQLite and are not ported.
- **Check-out / check-in.** To edit, Studio **checks out** a project: the
  server records the lock (user, device) and Studio downloads the latest
  bundle. Only the holder edits; other Studio PCs see the last checked-in
  bundle read-only with "Being edited by <name> on <device>". The holder
  works offline freely; Studio **checks in** (uploads a new bundle version
  and updates the directory rows) when the user is done and automatically
  every few minutes while online.
- **A project made offline** exists only in that Studio until its first
  check-in; Console sees and links it from then on.
- **Breaking a stale lock.** An Owner can break a lock in Console. The
  holder's production events still count (they never depend on the lock).
  The holder's unsynced edits are kept on that PC as a conflict copy that
  the holder can check in as a new project or discard; they never
  overwrite the newer bundle.
- **Projects from web orders (project 2):** the server never writes
  bundles. A paid order becomes a "project to build" in the directory;
  Studio builds the bundle locally from the order snapshot (with the
  shared `organizer-studio` crate) when a user accepts it, then checks it in.
- **Studio ↔ ERP facts** replace today's in-transaction workflows:
  - Studio sends **wristband facts** (material, quantity, printed rows, lock
    state) when they change; the server recomputes the **reservation** with
    the same `sheets_to_reserve` code (moved to a pure crate), so stock
    never forks.
  - **Generate keeps today's rule: short stock refuses Generate.**
    Online, Studio asks the server to take the sheets first (the server
    checks stock inside its transaction, as `consume_sheets` does today)
    and prints only after the server agrees. Offline, Studio may print up
    to the sheets **reserved for that wristband** as of its last sync
    (those sheets are already held for it, so no one else can take them);
    beyond that it refuses with "Connect to take more stock". Each run is
    a **production event** (wristband, run, sheets taken) with an
    idempotency key; offline events are sent in order later and the server
    consumes the reserved sheets and books the production journal. Stock
    never goes negative.
  - Studio reads materials, customers and Sales Orders it links to from the
    server (cached for offline).
  - Deleting a wristband or project (today's `cascade.rs`) sends a delete
    fact; the server frees the reservation.
- **Codes are unique across all of KEMXTRI.** The code registry (today's
  `dataset_issued_codes`, including retired codes) moves to the server.
  Drawing new random codes or a new number range **needs the server**
  (`POST /api/v1/codes/draw`), so two PCs can never issue the same code.
  Studio offline can edit, lay out and print data whose codes are already
  drawn, and can import uploaded codes; the import is checked against the
  server registry at check-in, and a clash blocks that wristband's Generate
  until fixed. Codes are global, not per wristband type, because projects
  3–4 resolve a scanned code to exactly one wristband.

### Data store

- **PostgreSQL 17** in Docker on the VPS, one database `kemxtri`, schemas
  per module (`inventory.*`, `sales.*`, …) plus `system` and `accounts`.
  Migrations per module in the module crate, run by
  `kemxtri-server` on start, tracked like today's per-module versions.
- **File store:** content-addressed files (SHA-256) on a Docker volume
  (artwork, datasets, canvases, exports, organizer uploads), served through
  the API with auth. Same layout as the organizer file mirror.

### Migration of today's data

- A one-time `kemxtri-server import` subcommand reads a copy of `kemxtri.db` and its
  assets:
  - ERP tables → PostgreSQL via the server's storage code;
  - Studio projects → uploaded to the server's project store, and the
    importing PC's Studio store is seeded from the same copy;
  - users: the person running it becomes the first Owner.
- **Verification report** (printed and saved): per module, row counts, stock
  on hand per material, open reservations, document totals per series,
  trial balance, and each report of today's Reports page for the last 12
  months, compared old vs new. Any difference stops the import.
- Runs first against a scratch copy, then once for real after a backup.

### Backups

- Nightly `pg_dump` (custom format) + file store snapshot at 02:00 Jakarta,
  14 kept on the VPS.
- Console on an Owner's PC pulls the latest dump and new files, as it pulls
  organizer backups today.
- A documented restore procedure tested once on a scratch VPS/container.

### Deploy

- Docker Compose (`deploy/prod`): `caddy`, `web` (the `kemxtri-server`
  image with both frontends), `postgres`. Only Caddy is public; PostgreSQL
  has no host port.
- Console and Studio installers (Windows) built by `pnpm tauri build` per
  app; each app checks the server's API version on sign-in and asks for an
  update when it is too old.

## Stages (for the plan)

1. **Server and data foundation:** `kemxtri-server` skeleton, PostgreSQL in
   Compose, auth verification, module migration framework, RPC + generated
   `api-client`, SSE.
2. **ERP port:** each ERP module's storage on PostgreSQL and its API,
   module by module (partners → inventory → sales → purchasing → finance →
   reports), each with its import step and a scratch comparison against
   today's SQLite results.
3. **Console as client, Studio moved out:** screens switched to the API,
   sign-in, offline read-only, live updates, Users settings; the Studio
   screens and modules move into `apps/native/studio`, which calls the
   server for stock while online.
4. **Studio offline and shared projects:** project directory and bundles,
   check-out/in, facts and production events, offline Generate within
   reservations, server code registry.
5. **Organizer data on PostgreSQL:** the server's organizer SQLite and the
   device-token sync replaced by PostgreSQL and RPC; portal stage 1
   features unchanged.
6. **Import, backups, deploy:** `kemxtri-server import` with its verification
   report, backups, installers, go-live on the VPS.

## My calls (the user can overrule any)

- Midtrans for collection, Midtrans Iris for payouts (projects 3–4).
- ID numbers encrypted at rest, shown masked, deleted 90 days after the
  event (UU PDP).
- One account system for every kind of user (in Rust since stage 1, user
  decision).
- Internal roles Owner and Staff to start.
- Console needs the server to change data; offline it is read-only from
  cache. Studio is fully offline for projects it has checked out.
- **Studio projects are checked out to one PC at a time** (lock on the
  server) instead of merging edits from several PCs; the server keeps a
  project directory (rows) plus the project bundle (today's `.kemxtri`
  file), so the Studio modules are not ported to PostgreSQL.
- **New codes are drawn only online** against the server registry; offline
  Studio prints data whose codes are already drawn.
- **Offline Generate is limited to the sheets already reserved** for that
  wristband; online Generate asks the server first. Short stock still
  refuses Generate, as decided for inventory.
- **A broken lock never loses work:** production events always count, and
  unsynced edits become a conflict copy.
- **One server process** (user decision after stage 1): API, accounts and
  both web frontends in `kemxtri-server`.
- PostgreSQL 17 on the same VPS (no managed database), schemas per module.
- The synchronous `postgres` crate + `r2d2` pool in `spawn_blocking`
  (facades stay synchronous), instead of async sqlx.
- RPC-style API mirroring today's Tauri commands one to one.
- **Delivery:** stages 1–5 merge into an integration branch `feat/hub`;
  `master` keeps today's one-PC app working until stage 6 imports the real
  data and goes live. Studio is moved out of Console in stage 3 (calling
  the server for stock while online) and gets offline sync in stage 4.
- The import subcommand grows module by module from stage 2 (it is also how
  each port is checked against real-shaped data); stage 6 adds Studio,
  the verification report and the real run.
- Portal stage 1's device token and Console ↔ organizer sync are retired
  in stage 5; the portal plans for stages 2–5 are rewritten as project 2
  on the hub.
- Optimistic concurrency with a `version` per record and 409 on conflict.

## Left to the builder

- Exact endpoint list and naming per module, as long as each current Tauri
  command has an equivalent.
- Query style inside each module's `infrastructure/postgres.rs`.
- How Studio's sync loop schedules uploads (reuse the organizer sync's
  backoff/outbox pattern).
- Keychain crate choice on Windows.
- How the verification report is formatted.
