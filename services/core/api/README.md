# KEMXTRI Core API

Core API (`kemxtri-api`) runs on Axum and PostgreSQL 17. It can also serve
the static TanStack Start builds of two web apps by request `Host`: the **Ticket
Marketplace** (`apps/web/main`, for attendees) and the **Organizer** dashboard
(`apps/web/organizer`). It keeps the existing HTTP RPC, live events, account
sign-in and dashboard data routes. Organizer profiles and price tables live in
PostgreSQL. The deployed web clients call these routes from the browser.
Legacy `/api/console/*` calls receive HTTP 410 `error.organizer.updateConsole`.

## Local development

Copy [the development environment example](../../../.env.example) to
`.env` and set two distinct development passwords. Use URL-safe
characters for the server password or percent-encode it in the connection
string. Run `pnpm dev:db` from the repository root. PostgreSQL listens on
`127.0.0.1:5433` and initializes the `kemxtri` database with a `kemxtri_server`
login that owns every schema the server creates. For a separate Compose
project, set `COMPOSE_PROJECT_NAME` and `POSTGRES_PORT` before running
`pnpm dev:db`, then use that port in `DATABASE_URL`.

Start the server from a PowerShell terminal.

```powershell
$env:DATABASE_URL = "postgresql://kemxtri_server:<server-password>@127.0.0.1:5433/kemxtri"
$env:DATA_DIR = Join-Path ([IO.Path]::GetTempPath()) "kemxtri-dev-data"
pnpm dev:api
```

In a second terminal, set the same `DATABASE_URL` and run `pnpm dev:worker`.
The worker connects to PostgreSQL independently and waits for shutdown.
Core API still owns migrations, scheduled backups and expiry cleanup.

Start each web with `pnpm --filter @kemxtri/web-<app> dev` (`main`, `auth`, `organizer`, `team`) in its own terminal.

| App | Local URL |
| --- | --- |
| Main | http://localhost:3000 |
| Auth | http://localhost:3001 |
| Organizer | http://localhost:3002 |
| Team | http://localhost:3003 |

Main and Organizer proxy `/api` to port 8080 and preserve the request `Host`.
Set `KEMXTRI_DEV_SERVER` to change the proxy target. If you change a web port,
set its API origin to match the browser URL.

`pnpm build` generates `dist/client` and `dist/server` for each TanStack Start
web. Turbo caches both under `dist/**`. Core API serves the Main and Organizer
client bundles behind Caddy, using `index.html` as the fallback for direct
links. Set `MARKETPLACE_ORIGIN` and `ORGANIZER_ORIGIN` to the two origins
pointing at the API for a production-like run. Auth and Team entry points run
via their own web dev or preview commands.

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | required | PostgreSQL 17 or newer (RPC uses `transaction_timeout`), connection for the server login |
| `XENDIT_BUSINESS_ID`, `XENDIT_CALLBACK_TOKEN` | optional pair | Enable verified Payments API capture intake at `POST /v1/webhooks/xendit` for one configured merchant |
| `XENDIT_LOOKUP_API_KEY` | optional | Worker credential for read-only Payments API lookup. Capture jobs wait for this credential before lookup. |
| `XENDIT_LOOKUP_ORIGIN` | `https://api.xendit.co` | Local fixture override accepts only a numeric HTTP loopback origin. |
| `HUB_LOCAL_MAIL_DIR` | optional | Private directory the Worker writes verification, reset and invitation links to when the link origin is local and Resend is unconfigured. See [local account links](#local-account-links) |
| `DATA_DIR` | required | Data folder: uploaded files under `files/` and, from hub stage 6, `backups/` |
| `ORGANIZER_ORIGIN` | `http://localhost:3002` | Dashboard origin; sets cookie names, link targets and the allowed `Origin` |
| `MARKETPLACE_ORIGIN` | `http://localhost:3000` | Marketplace origin, same use; must differ from the dashboard origin |
| `HOST`, `PORT` | `127.0.0.1`, `8080` | Listen address |
| `ORGANIZER_DIR`, `MARKETPLACE_DIR` | `apps/web/organizer/dist/client`, `apps/web/main/dist/client` | Built frontends |
| `FILES_DIR` | `$DATA_DIR/files` | Content-addressed file store |
| `TRUST_PROXY` | `false` | Trust the proxy's `X-Client-IP` for rate limits |
| `ORGANIZER_DOCUMENT_MAX_BYTES` | `5242880` | Largest proof file (PDF, JPEG or PNG) an applicant may upload to an organizer application, 1 to 20971520 |
| `ORGANIZER_HOLIDAYS` | empty | National holidays and collective leave as WIB dates (`2026-12-25,2026-12-26`). Review deadlines skip them, in addition to Saturdays and Sundays. F02-03 owns the maintained calendar |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | empty | Both enable Google sign-in |
| `RESEND_API_KEY`, `MAIL_FROM` | empty | Worker only. Both enable Resend delivery of verification, reset and invitation email. Blank keeps the queued email local (see below) |
| `RESEND_WEBHOOK_SECRET` | empty | Core only. Signing secret (`whsec_…`) that enables `POST /api/v1/webhooks/resend` to project delivery status |
| `CONTACT_EMAIL`, `CONTACT_PHONE`, `CONTACT_ADDRESS` | empty | Shown on the Contact page |

### Email delivery

Verification, password reset and staff invitation emails go through one queue.
The request that issues the link also inserts a `notifications.deliveries` row and
an outbox job, so a rolled-back or replayed operation sends nothing extra. The
Worker (`kemxtri-worker`) claims the job and sends through Resend with
`Idempotency-Key: kemxtri-email/<delivery id>`. Retries reuse the same ID and
payload. The template revision is stored per email, so a rollout never changes a
queued message. Address, link and name stay in the row only while the email is
queued. Logs, outbox events, job rows and status carry the opaque delivery ID,
kind, template version, attempt and status.

An email is skipped as `superseded` when its link was replaced, consumed, expired
or released, or when the account moved to an identity provider
(`oidc_issuer IS NOT NULL`). The provider then owns that account's email.

`POST /api/v1/webhooks/resend` verifies the Svix signature and stores each event
once. The Worker projects `delivered`, `delayed`, `bounced`, `failed`,
`suppressed` and `complained`, ignoring stale events. Owners (Console session)
read `GET /api/v1/operations/notifications` for the newest deliveries (filters
`kind`, `state`, `limit` up to 100, no addresses or links) and
`GET /api/v1/operations/notifications/{id}` for the state, template version,
attempts and provider ID. States: `queued`, `accepted`,
`delayed`, `delivered`, `bounced`, `failed`, `suppressed`, `complained`,
`local_captured`, `local_capture_failed`, `unconfigured`, `superseded`,
`expired`, `rejected` and `review`. `review` means the outcome needs an operator,
for example after the safety cap of 120 attempts or a payload conflict. Reissue
the link instead of replaying it.

Retries follow time, not a short attempt count: the delay doubles from 10 seconds
to 15 minutes (a `Retry-After` can only lengthen it) and stops when the link
expires or 24 hours after the first attempt, the lifetime of the idempotency key.
A refused API key or sender (401, 403, 422 `invalid_from_address`) keeps the
email queued until the configuration is fixed. A Worker without a Resend key
logs a warning and only captures local links. The Worker handles one email per
500 ms tick, below Resend's default of two requests per second.

### Local account links

For the F01-02 login comparison or a local reset or invitation test, use the
default HTTP localhost origins and leave the Resend settings blank. Start Core and
the Worker with `HUB_LOCAL_MAIL_DIR` set to an existing scratch directory that only
your user can read and that lies outside the served directories and backups.
After the Worker logs `status=local_captured` for the delivery, read the newest
`verification-*.txt`, `password-reset-*.txt` or `internal-invitation-*.txt` from
that directory. Treat the file as a credential and remove it after the test.
Non-local origins never write files and end as `unconfigured`.

Send the fixture's account requests directly to Core API (`http://127.0.0.1:8080`
by default) with `Host: localhost:3002` and `Origin: http://localhost:3002`.
The Vite proxies can replace `Host` and log query strings.

- Login comparison: `POST /api/auth/sign-up/email`, then send the verification
  link's path and query to the same listener and check the redirect to
  `/verify-email?verified=true` without following it.
- Password reset: `POST /api/auth/request-password-reset`. Invitation: use the
  link captured after `invite_user`. Read the query's `token` locally and send it
  with `newPassword` as JSON to `POST /api/auth/reset-password` with the same
  headers. Expect HTTP 204.

Avoid verbose request output, which can expose credentials from URLs or bodies.

`GET /health` returns `200 ok` when the server can reach PostgreSQL, and
`GET /api/health` returns `{"ok":true}` for the same check. Startup waits up to
60 seconds for PostgreSQL, checking every two seconds.

### Recovery operations

An Owner can use the opaque reference from a failed job or Studio replay with
`GET /api/v1/operations/jobs/{id}`. Lookup outcomes show whether the provider
confirmed the stored capture, reported different details, or was unavailable.
`POST /api/v1/operations/jobs/{id}/replay` with a `reason` repeats the read for
the original reference. Callback and lookup compare positive capture amounts as
exact decimals. Keep the Worker lookup key scoped to read access.
[Xendit payment lookup contract](https://docs.xendit.co/apidocs/get-payment)

For an old Studio ACK with missing proof, verify the original project against
Studio records. An Owner with access to that project can post `projectId` and
`reason` to `/api/v1/operations/studio-legacy-replays/{id}/acknowledge`. Studio's
next retry receives the saved result, including when Studio increments its
attempt suffix. Historical claims without a fingerprint require this review
even if another current project has matching facts. Studio generates UUIDv4
roots for new outbox rows. Existing SQLite rows keep their UUIDv7 roots and
their original request keys. New Studio sends UUIDv4 rows to
`/api/v1/studio/outbox/{command}`. Older Core releases never accept that route.
When a historical root has no surviving
claim, changes to facts, deletes and retirements enter review. An
acknowledgement leaves the current generation in place.

When an Owner verifies that a reviewed facts or delete request is still
intended, post the original `request`, `projectId` and `reason` to
`/api/v1/operations/studio-legacy-replays/{id}/apply`. Core compares the
request fingerprint and the generation captured at review, then applies the
intent once and records its response. An already committed historical ACK
can be acknowledged only. Retry the same root in Studio after resolution.

Retirement verifies project and device access for mutations and cached
acknowledgements. To resolve an ambiguous retirement, post `reason` to
`/api/v1/operations/studio-retirements/{id}/dismiss` to leave existing codes in
place. If retirement is required, verify the intended codes in Studio and post
`projectId` and `reason` to `/api/v1/operations/studio-retirements/{id}/retire`.
The reference identifies a fixed snapshot. A changed generation returns 409
and requires a fresh intent for the current state. An Owner can resolve the
review while a staff device retains the checkout. Studio replay still checks
that the originating device has permission.

Studio saves the code list and any server generation proof in the same
SQLite outbox item when it creates the retirement. Before the first send,
it records which locally reactivated codes to keep and marks the outcome as
unconfirmed. Studio waits for that outcome before reactivating any code that
could still be retired by the request. An explicit retirement without an
enqueue proof opens a review. A later registration invalidates the proof for
that code if the retirement still targets it. A wristband scope change
invalidates the proof and any earlier review snapshot. This includes a create
and delete between two observations of an absent wristband, and a Studio
directory wipe. Routine facts preserve the scope. Studio holds a project's
checkout while a Generate run or queued change is unresolved. An old item
whose project cannot be recovered holds release until the item is resolved.

Studio treats a v7 retirement carried from an older binary as potentially sent
even when its local attempt count is zero. If a target is active, Studio uses
`/api/v1/studio/legacy-retirement/codes_retire` to replay or start review without
retiring the target again. A cancelled v7 production report stays parked until
Core confirms the return of its original run.

Studio journals the key and payload before sending to
`/api/v1/studio/registrations/{command}`. The local edit commits its own marker
in the same SQLite transaction as its data. After a crash or rollback, Studio
uses `/api/v1/studio/registration-receipts/{command}` with the original key and
payload. Lookup returns the committed receipt, acknowledges a cached rejection
as having no effect, or records a cancellation that fences a delayed send. A
restart processes registration cleanup before publishing queued wristband
facts. The fact sender also checks for cleanup when claiming an item.

Studio pairs a wristband delete with any bulk retirement it requests. The
delete carries the originating project and generation proof from
`/api/v1/studio/wristband-delete-proof`. Core records the successful delete
root and the affected generations. A bulk retirement must match that
receipt, including when registration arrived ahead of wristband facts.
Missing or stale evidence opens review when the operation can affect data.
Project deletion uses `/api/v1/studio/project-delete-proof` to bind the
project, checkout, bundle versions and child delete roots. Studio waits for
the child deletes and their queued bulk retirements. Core checks the original
child receipts, any still-active code generations, and the absence of live
wristbands before applying the project delete. A later empty child delete gets
its own receipt. Deleting an existing project through ordinary RPC also
requires bound outbox evidence or an explicit Owner-reviewed intent. Backup
restore and project-file import use the same wristband delete path for removed
wristbands. Replacement cancels overlapping deletes that have never been sent
and waits for uncertain requests to settle.
A partial replacement keeps deletes and retirements for wristbands that remain
absent. Owner Apply checks the checkout against the original user and device
and audits the Owner as the decision maker. Project and wristband tombstones
keep an old review from reviving a resource deleted in the meantime.
Wristband delete review and v4 proof both retain the checkout generation. A
project with a bundle requires the originating checkout for any fresh delete
mutation. Applying a v4 delete records the original root so its bulk retirement
and project delete can use the same receipt.

Studio records Generate before rendering, whether connected or offline. It
records staged output checksums before publication and publishes the PDF
last. Startup can complete a staged publication or confirm that its PDF
already appeared. Sheets stay charged once the output intent commits.
Recovery checks the original export and dataset lock, including reprints, and
honors the original overwrite choice. Facts wait for offline publication and
its production ACK before changing the reservation. A failed production report
keeps its original run and request for retry or review. The ACK removes the
queued report and debits the offline allowance in one SQLite transaction.
Studio keeps each debit through refresh and restore until Core acknowledges
facts covering the export and printed rows associated with that debit. Studio
keeps the local export binding out of the production RPC body. An older facts
ACK cannot clear a newer debit, and an older backup cannot replace print
evidence that is still awaiting acknowledgment.
A legacy export with an uncertain publication state requires an explicit
decision before returning sheets.

### Command line

```powershell
cargo run --locked -p kemxtri-api -- create-owner --email owner@example.com --name "Shop Owner"
```

`create-owner` creates a verified internal Owner and prints a generated password
once.

### Importing the one-PC app's data

```powershell
cargo run --locked -p kemxtri-api -- import --sqlite <copy.db> --assets <copy of the assets folder> `
  [--modules all|partners,studio,codes,inventory,sales,purchasing,finance,organizer] `
  [--owner-email <email> --owner-name <name>] [--seed-studio <new folder>] `
  [--wipe [--i-understand-this-is-the-live-server]]
cargo run --locked -p kemxtri-api -- verify --sqlite <copy.db> [--modules …]
cargo run --locked -p kemxtri-api -- verify-files
```

`import` copies a SQLite copy of the old `kemxtri.db` into PostgreSQL and the file store and proves it arrived. The ordered go-live steps are in [docs/runbooks/GO-LIVE.md](../../../docs/runbooks/GO-LIVE.md).

- **The source.** Use SQLite's backup API to copy a running app's database. The command requires the database and `--assets` paths to be outside `%APPDATA%\KEMXTRI` and opens the database copy read-only. The destination module tables must be empty. Imported rows record `import` as `changed_by`.
- **One transaction.** Resetting selected modules, importing rows and verifying them share one transaction. Any difference rolls back the replacement and preserves the previous rows and referenced bundles. The importer writes the failure to the report beside the source copy. A process interruption can leave unreferenced files. A successful Studio reimport with `--wipe` cleans them up.
- **Studio.** Every project becomes a bundle (the `.kemxtri` file, built with the same code Studio uses for a check-in) in the file store and `studio.bundles` version 1, plus its directory rows. The artwork files come from `--assets`. A missing or damaged file stops the import and reports its name. `--seed-studio <new folder>` writes the importing PC's Studio store (`kemxtri.db` and `assets/`) with each project checked in at version 1. Move the store to `%APPDATA%\KEMXTRI Studio` while Studio is closed.
- **`codes`** fills the central registry from `dataset_issued_codes`, retired entries included; a code issued to two wristbands keeps its active (else newest) row. **`inventory`** rebuilds the sheet reservations from the studio directory. **`organizer`** copies the price tables.
- **`--owner-email`/`--owner-name`** creates the first Owner (as `create-owner` does) inside the same transaction and prints the generated password once.
- **The report** `import-report-<date>.txt` and `.json` are written next to the copy: the rows imported per table, what was **skipped on purpose** with its count and reason (orphan export runs, codes issued twice, rows of deleted projects), and one line per comparison, `old | new`: row counts, stock per item, reservations per wristband, totals per document series and status (drafts, voided and deleted documents included), the trial balance per account, the Sales, Purchasing, Stock, Profit & Loss and Balance Sheet reports for each of the last twelve months (the new side runs the server's own report code), the code registry by status, projects and wristbands by status, and that each bundle file in the store is whole. Any table of the copy no rule covers is itself a difference. Exit code 0 only with 0 differences.
- **`--wipe`** resets only the selected modules. Studio projects and the code registry can be selected separately. A remote database host requires `--i-understand-this-is-the-live-server`. Every host, including one reached through an SSH tunnel, is checked for user edits, Studio checkouts and codes of unknown origin before replacement.
- **`verify`** runs the same comparison on a database as it is, for example one restored from a backup, and changes nothing. **`verify-files`** checks that every bundle the database lists is in the file store, with the right SHA-256 and size.

### Backups

Each completed date in `DATA_DIR/backups/` has a `kemxtri-<date>.dump`, a `files-<date>/` bundle archive and a `files-<date>.json` manifest with sizes and SHA-256 hashes. PostgreSQL 17's `pg_dump -Fc` and the bundle list share one exported snapshot. The archive preserves the bytes when Studio rotates older versions. The scheduler makes backups from 02:00 Asia/Jakarta and retries publication failures after 30 minutes. It retires sets 30 days after their manifest creation time, including when the day's backup is already complete. For a date-only manifest it uses the end of that Jakarta day. A `.json.expired` marker hides the set and lets cleanup resume after interruption. The deployment guide covers [restoring a dated set](../../../docs/runbooks/PRODUCTION-DEPLOYMENT.md#restore).

An Owner's Console uses `backups_list`, `files_since { after }` (500 files per page), `GET /api/v1/backups/{name}` and `GET /api/v1/files/{sha}`. Both download routes support byte ranges. A pull verifies the dump, its referenced bundles and the current file mirror. The `files_since` response includes `inventorySha256` for the full sorted inventory. Console verifies this value across all pages before removing local files from the mirror. For a local check, set `HUB_JOBS_NOW=<seconds>` to trigger a backup after startup when both site origins are local. Set `PG_DUMP` to override the PostgreSQL 17 executable.

### Accounts

Accounts, sessions and one-time links live in the `accounts` schema, owned by the
server login. Passwords use scrypt. Browsers get an `HttpOnly`, `SameSite=Lax`
session cookie, named per site (`__Host-kemxtri-organizer` over HTTPS,
`kemxtri-organizer` on plain-HTTP development origins; `-marketplace` for the
marketplace), so the two sites never share a session. A sign-in request without an `Origin` header, as sent by
Console and Studio, receives a bearer `token` in the JSON body instead. Public
signup creates organizers on the dashboard and attendees on the marketplace, and
sends a verification link. In a browser an account signs in only on its own site; native apps (no `Origin`) can sign in with any account. Internal
accounts are created only with `create-owner` for now. `GET /api/sites` returns
both public origins.

Cookie-authenticated writes must send the `Origin` of the site they came from. The RPC
endpoint accepts bearer tokens only.

#### Upgrading to accounts v2 (OIDC)

These changes apply even while OIDC is not configured:

- Google sign-in no longer attaches itself to an account with the same email. It
  signs in to the account that already holds the Google subject, or creates a
  new account when the email is free.
- A password set through a reset link still signs in, but no longer proves
  ownership when linking an identity. Those users need a recovery code.
  Accepting a staff invitation is not affected.
- The last-Owner guard counts only Owners who can sign in: linked to the
  configured issuer, or holding a password while legacy sessions are allowed.
  An Owner who only has Google sign-in does not count.
- The upgrade deletes the pending links of internal users without a password
  (earlier invitations). An Owner invites them again.

With OIDC configured, an operator with private database access has three
commands. Each takes a reviewer ID and a case reference without personal data,
after the person's ownership has been checked outside the app:

- `issue-oidc-recovery <user-id> <reviewer-id> <case-ref>` prints a recovery
  code, valid for 30 minutes, for an enabled account that is not linked.
- `release-oidc-identity <user-id> <reviewer-id> <case-ref>` is for someone who
  signed in with a new email before activating their earlier account. It
  disables that new account, keeping its data, and frees the identity. Check the
  new account's activity first. It refuses internal accounts, accounts with a
  password or Google subject, and accounts that were unlinked before.
- `unlink-oidc-identity <user-id> <reviewer-id> <case-ref>` is for a linked
  account whose provider user is lost, or was linked by someone else. The
  account keeps its ID and data. The command ends its sessions and removes the
  identity, password, Google subject and pending links, so nothing earlier can
  link or sign in to it. It also works on a disabled account, which stays
  disabled; unlink a misused account before enabling it again. Lock or remove a
  misused provider user first, then issue a recovery code. The person signs in
  at the provider with their new user and activates the account with that code.
  An Owner can also invite an unlinked internal account again, and the password
  from that invitation can link it. Do not invite it while its mailbox is
  suspect.

Refused links and email collisions are recorded in `audit.audit_logs` with
`target_type = 'oidc_identity'` and outcome `denied`. The identity is stored as a
digest; `identity_already_linked` rows name the account that holds it.

For scratch verification, create databases named `kemxtri_scratch_*`, give
`kemxtri_server` CREATE on the database and the `public` schema, and drop the
scratch databases after use. The server builds on Rust 1.92. Use Rust 1.93 or
later for the pinned Specta generator.

## Commands

Send `POST /api/v1/rpc/<command>` with a camelCase JSON arguments object and an
`Authorization: Bearer <token>` header. The request limit is 25 MiB and the HTTP
deadline is 30 seconds. Errors use `CommandError` with `kind`, `message`,
localized `text`, and `field` for input errors.

| Access | Allowed callers |
| --- | --- |
| Public | Anyone |
| Signed | Any active account |
| Internal | KEMXTRI internal accounts |
| Owner | Internal accounts with the Owner role |

`app_info` is public and returns `apiVersion` and `serverTimeMs`.
`whoami` requires a session and returns `userId`, `kind`, `role`, `name` and
`email`. Disabled accounts and missing, expired or revoked sessions receive
`401 error.auth.signedOut`. A signed-in caller without the required access
receives `403 error.auth.forbidden`.

Add commands to the registry in [`src/rpc/mod.rs`](src/rpc/mod.rs) with their
access, argument fields, return type and changed topics. Run `pnpm api:client`
after changing the registry or its types. The generated `@kemxtri/api-client`
methods take positional arguments in registry order, followed by optional
request options.

### ERP modules

Each ERP module owns a PostgreSQL schema. Its migrations are one step 1 that is
today's final SQLite schema, plus audit columns on every table and a `version` on
the records people edit. Use cases, rules and errors are unchanged; only storage
and the facade constructor changed (`Partners::new(tx, clock, audit)`).

| Schema | Crate | Commands |
| --- | --- | --- |
| `partners` | `kemxtri-partners` | 6 (customers and suppliers) |
| `inventory` | `kemxtri-inventory` | 18 (items, categories, movements, opnames, material stock) |
| `studio` | `kemxtri-studio-directory` | none yet: projects, wristbands and export runs the ERP reads |
| `sales` | `kemxtri-sales` | 20 |
| `purchasing` | `kemxtri-purchasing` | 21 |
| `finance` | `kemxtri-finance` | 28 (accounts, journal, cash and bank, expenses) |
| `organizer` | `kemxtri-organizer` | 3 (price draft, save, publish) |

Reports (5) and the ERP dashboard (1) read these through
[`src/services`](src/services), which also holds the workflows that span modules
(`ledger`, `stock`, `sales`, `purchasing`, `finance`, `partners`, `reports`,
`dashboard`, `organizer`). Every ERP command is `Internal`. These are `Owner`: adding,
editing, deactivating and deleting accounts, adding a bank account, opening balances
and the inventory opening, the company details (`sales_save_company`), and
`publish_organizer_prices`.

Money and quantities are `BIGINT`, times are Unix milliseconds, and text is
ordered as bytes (`COLLATE "C"`), as SQLite did. Rules that matter with many
users:

- A write that decides from a total (stock on hand, an order's delivered
  quantity, an invoice's paid amount, the document's status) locks the row it
  decides from and then reads in a new statement, so it sees what the previous
  holder committed. Documents of an order lock the order first.
- A document number comes from its series: Sales and Purchasing take it by
  updating (or locking) the series row, Finance and Inventory under a
  transaction-scoped advisory lock. Concurrent documents get consecutive numbers.
- Events dated "today" that are not tied to a document date (voids, stock
  adjustments) use the shop's day, Jakarta (UTC+7).
- Save commands for editable records accept `expectedVersion` (`None` skips the
  check): partners, items, opnames, sales and purchasing drafts, accounts,
  expenses and manual journal drafts. The category save takes it as a separate
  argument because the category DTO is also its output, and the organizer's price
  draft takes `expectedRevision`. A stale version returns `409 error.conflict`.

### Users and Studio

The **Owner** commands `list_users`, `invite_user`, `set_user_role` and
`set_user_disabled` manage internal accounts (topic `users`). An invitation
creates a verified user without a password and queues the reset link, valid for a
week, for the email address in the same transaction. The Worker mails it when
`RESEND_API_KEY` and `MAIL_FROM` are set, or captures it for a local test (see
[local account links](#local-account-links)). The last enabled Owner can't be
demoted or disabled (`error.users.lastOwner`); disabling a user deletes their
sessions, so the next call of a signed-in user answers 401.

Studio talks to the server with Internal commands: `studio_project_facts` and
`studio_wristband_facts` store what the ERP needs of a project or wristband (the
reservation is recomputed in the same transaction), `studio_delete_facts` frees a
deleted wristband or project, and `production_take` / `production_return` take
and give back the sheets of one Generate run. The run key makes both idempotent,
so a retry takes the sheets once; short stock refuses with
`error.inventory.shortStock`. `list_studio_projects` and `list_studio_wristbands`
let Console's Sales screens pick a project and a wristband.

A desktop app signs in at `/api/auth/sign-in/email` without an `Origin` header,
and the server picks the site by the request's `Host`, so for a local server set
`ORGANIZER_ORIGIN` to the address the apps use (for example
`http://localhost:8080`).

Console and Studio bind the saved session to that server address. Changing it
requires signing in again. Upgrading from a build that saved only a token also
requires one new sign-in.

### Idempotency and versioning

For a signed write, send a fresh `Idempotency-Key` of 1–100 characters. Reuse the
same key when retrying that write. The first transaction claims the key and saves
its response. Concurrent duplicates wait for it and replay the stored status and
body. Reusing a key for a different command returns 409. A server failure rolls
back the claim so the client can retry. Responses expire after seven days.

Editable records carry `version BIGINT NOT NULL DEFAULT 1`. Save commands take
`expectedVersion` and match it in the update, incrementing `version` atomically.
A stale version returns Conflict (`409`, `error.conflict`).

### Audit context

Each command runs in one PostgreSQL transaction. Module writes record
`changed_by TEXT NOT NULL` from the actor's user ID, `changed_at_ms BIGINT NOT NULL`
as Unix milliseconds, and a nullable `device_id UUID` from the actor. The server
ignores an invalid `X-Device-Id` header.

## Live events

`GET /api/v1/events` requires a bearer token. It sends SSE `changed` events with
data such as `{"topic":"sales"}`, an initial 3-second retry, and a comment heartbeat
every 25 seconds. Topics are `partners`, `inventory`, `sales`, `purchasing`,
`finance`, `studio`, `organizer` and `users`.

A successful write publishes its declared topics after commit as the server
releases the RPC response body. A response replay never publishes again. Clients
process RPC replies and SSE notifications independently on their respective
connections. In the TypeScript client, `subscribe` retries with 3-to-30-second
backoff. Invalidate the relevant data in `onTopic` and refresh all subscribed
data in `onReconnect` to include changes made during the gap.
