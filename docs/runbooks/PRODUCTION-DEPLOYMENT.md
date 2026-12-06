# KEMXTRI Core deployment

The gate [G-VPS](../business/TASKS.md#g-vps) must pass before the pilot cutover and
before any production deployment: the identity provider needs its acceptance on
the real server first.

## First deployment

1. Provision a Hostinger KVM 2 VPS with Ubuntu 24.04 LTS. Point the Main, Organizer, Auth and Team DNS A records at its IPv4 address. Keep the Main and Organizer domains already used by clients.
2. From the VPS console as root, copy over [setup-vps.sh](../../infra/deployment/prod/setup-vps.sh) and the dev PC's SSH **public** key. Run `bash setup-vps.sh /path/to/dev-pc-key.pub`. Open a second connection as `kemxtri` using that key and verify it works before closing the VPS console.
3. As `kemxtri`, create `/opt/kemxtri/.env` from [.env.example](../../infra/deployment/prod/.env.example) and set its permissions to `600`. Set all four domains, the Main and Organizer HTTPS origins, and distinct PostgreSQL passwords. For verification, password reset and invitation emails, use a Resend API key and a verified sender (only the Worker receives them). To project delivery status, add the Resend webhook signing secret as `RESEND_WEBHOOK_SECRET` (it must start with `whsec_`, or the API refuses to start) and point the webhook at `https://<organizer-domain>/api/v1/webhooks/resend`. To offer Google sign-in, set both Google values and register `https://<organizer-domain>/api/auth/callback/google` with the OAuth client.
4. On the dev PC, create `infra/deployment/prod/.env.deploy` with `DEPLOY_HOST` set to the VPS hostname or IPv4 address and the same four `*_DOMAIN` values as the VPS. Connect with SSH once to verify the VPS host key. From a clean branch, run `pnpm prod:deploy`. The host builds the commit in `releases/<commit>`, waits for Compose readiness, and verifies the web identity and the Caddy and Core API revisions through all four HTTPS hosts while holding the release lock. It records the verified release only after these checks pass.
5. Open the dashboard at the organizer origin to confirm it loads. Console needs no token: it signs in to the server like every other client, and it publishes organizer prices through the server's API.

PostgreSQL keeps accounts, sessions, Organizer data and Hub records in `pgdata`. The `web` service runs Core API and serves the Main and Organizer TanStack Start client builds. It shares `prod_data` at `/data` with the private Core Worker. Caddy serves the Auth and Team builds, proxies `/api` to Core API and stores its certificates separately. The release stops the old API and Worker before running `web migrate` once. API startup checks the migration history, and Worker owns backups and expiry cleanup by default. To keep those jobs on a current compatible API during a staged transition, set `KEMXTRI_SCHEDULE_OWNER=api` for both services. Stop legacy containers before enabling Worker scheduling. [Backups and restore](#backups-and-restore)

For the real move from the one-PC app (import, installers, first sign-in) follow the ordered runbook in [GO-LIVE.md](GO-LIVE.md).

## Roll back an application release

Confirm that the rollback release supports the live database schema and that a complete backup is available. From a clean checkout on the dev PC, run `pnpm prod:deploy --rollback`. The deployment host uses the existing tagged images and keeps the database and file volumes, including writes after the release.

**Rolling back to an image older than the F01-09 notifications migration (module `notifications`, v1) requires restoring the database.** The F01-08 image does not know the notification queue tables, so it cannot run against a schema that has them, and verification, reset and invitation emails queued after the migration would be lost. Restore a backup taken before the release as described in [Roll back across database versions](#roll-back-across-database-versions), then re-issue any pending links.

`/opt/kemxtri/deploy.verified` records the current and previous verified checkout paths followed by their Compose configuration hashes. The host keeps the rendered configurations in `deploy/layouts/`, which is private because the files contain runtime credentials. A retry for the same commit and configuration returns without restarting services when Worker and HTTPS probes are healthy. It can recover a missing local tag from the verified container's image. `deploy.pending` records the checkout, configuration hash and operation that reached the service transition. An interrupted rollout selects the last verified writer or its recorded compatibility fallback after checking the schema. An interrupted rollback retries the same selected writer and layout. After a verified deployment, rollback selects its predecessor, including changes to configuration on the same commit. Keep both recorded checkouts, layouts and images available.

The first release after the R-01 repository restructure moved the release files from `deploy/prod/` to `infra/deployment/prod/`. A previous verified checkout made before R-01 therefore has no `infra/deployment/prod/compose.yaml`, and the release runner will not accept it as the rollback target. Roll back across that boundary by redeploying the old commit from its own checkout, not with `--rollback`.

For a release that adds migrations, run `pnpm prod:deploy --prepare-fallback` from a clean checkout of the intended compatibility writer. It builds the images, validates configuration, reads the migration plan, and records the frozen layout in `deploy.fallback` without stopping services or migrating the database. The compatibility writer preserves scoped claims and serves inventory updates through the in-process SSE path. Durable job consumption and Xendit intake pause while this writer is active. Queued work stays available for the next normal deployment.

Run `pnpm prod:deploy` from the intended active release. Before stopping services, the release runner compares the candidate's migration plan with the current writer or the prepared fallback. A missing or mismatched fallback stops the rollout if the current writer cannot read the candidate schema. After migration, `pnpm prod:deploy --rollback` checks the schema before switching to the recorded compatible writer. During a failed deployment, it uses the recorded fallback if the last verified writer rejects the database schema. The same checkout can provide both modes through separate recorded layouts. To test the release transitions without deploying, run `bash tests/contract/f01-08-release.sh`.

### Cut over the Studio writers to system v3

Rehearse with a staging database and saved Studio workspaces first. Before approving production cutover, inventory every Studio writer and freeze new edits on the old binary. While the old Core writer still serves RPC, let pending operations drain. For each remaining item, keep a private SQLite backup and reconcile its original key, operation and outcome with server evidence. Carry unresolved items in the upgraded workspace with their existing keys and record their recovery references. Secure the backup and recovery notes because queue bodies may contain sensitive data. A resolved prior outcome can be acknowledged through Owner review. Use Owner apply only after confirming the original fact or delete was never committed and still targets the expected generation.

Verify and install the replacement Studio build on each recorded writer. Keep edits paused until Core cutover finishes. The replacement keeps existing v7 keys and uses v4 for new items. It holds v4 work while the dedicated route is unavailable. On Core v3, v7 facts, delete, retirement, production report and production return requests with no provable receipt are held for review, including new edits from the old binary. The old binary marks that response as failed and holds later work in the same scope. Reads and provable replays still use the old RPC route. Restore service on missed writers by upgrading their workspace in place and reconciling each held key.

An explicit v4 code retirement can apply automatically when Studio saved a generation proof with the intent. Before submitting it, Studio excludes codes used again locally and records that choice in SQLite. Once submission has started, subsequent attempts reuse the recorded targets. A later reactivation allows only replay or review. When a local edit has no proof at enqueue time, Core opens a review. Resolve it using the saved workspace and the generation identified by Core. Studio keeps the project checked out if a retirement still needs attention.

For historical production reports and returns, verify the original key and payload from the preserved workspace. The review opened by a retry leaves the original run unbound until an Owner makes that check. Send the exact original object as `request` and the evidence reference as `reason` to `/api/v1/operations/studio-legacy-replays/{reference}/acknowledge` for a committed result. For an intent verified as unsent, send the same two fields to `/api/v1/operations/studio-legacy-replays/{reference}/apply`. The server checks the current run and applies it once when a committed outcome is absent. Retrying the original key returns the bound outcome.

Save `/opt/kemxtri/deploy/studio-drain.tsv` with mode 600. Put `studio-cutover-v1` on the first line. Each remaining tab-separated row records an opaque 32-character lowercase hex device reference, the 64-character lowercase SHA-256 of the installed Studio artifact, the literal `writer-upgraded`, the number of drained queue items, the number carried in the backed-up workspace and the 64-character lowercase SHA-256 of the private recovery notes. For a verified inventory with no writers, use the single line `studio-cutover-v1-no-writers`. The operator attests the inventory and workspaces. The release runner can verify the receipt and server transactions.

From the active candidate checkout, after preparing the compatibility writer, run `pnpm prod:deploy --prepare-studio-cutover`. Resolve any pending release first. The runner verifies the live writer's image and recorded Compose configuration before issuing the receipt. The receipt binds the current writer, candidate and fallback layouts, inventory digest and database transaction snapshot. Run the normal deploy while the old writers remain frozen. The runner verifies the receipt before stopping services and checks the database snapshot again before migrating. If it detects a late commit after stopping services, use `--rollback` to restore the verified writer, reconcile the extra work and prepare a new receipt. After cutover, verify a live Studio replay and the next item on the upgraded writer before lifting the freeze. Keep the compatible fallback available.

On an existing host, save the environment of the healthy legacy deployment using `install -m 600 .env .env.legacy` in `/opt/kemxtri` before editing `.env`. Keep the accepted legacy checkout in `src`. The first Core deployment compares the saved environment with the running legacy containers and records their image IDs for rollback. If preflight rejects the snapshot, recover the accepted configuration before attempting the transition.

Check HTTPS `/` and `/api/health` for each host served by the previous release. Repeat the legacy Organizer and Windows smoke tests and verify writes made after the rollout. Use [the restore procedure](#restore) for recovery from a snapshot in a separate environment.

## Create the first Owner

On the deployment host, open the last verified deployment after the web service is ready. Use this setup in each VPS shell that runs the commands below.

```sh
set -eu
cd /opt/kemxtri
active=$(sed -n '1p' deploy.verified)
test -f "$active/infra/deployment/prod/compose.yaml"
layout="deploy/layouts/$(sed -n '3p' deploy.verified).json"
test -f "$layout"
hub() { docker compose -p kemxtri-prod --env-file /dev/null -f "$layout" "$@"; }
```

```sh
hub exec web kemxtri-api create-owner --email owner@example.com --name "Shop Owner"
```

The command creates a verified internal Owner and prints the generated password once. Save it securely before closing the terminal. A one-step import can also create the first Owner with `--owner-email` and `--owner-name`.

## Backups and restore

Every night from 02:00 Asia/Jakarta the schedule owner takes a PostgreSQL snapshot and saves three items in `/data/backups/` on `prod_data`.

- `kemxtri-<date>.dump` contains the whole database in PostgreSQL custom format.
- `files-<date>/` holds the exact Studio bundles referenced by that snapshot, including versions that Studio subsequently removes. Bundles are hard-linked when the file system supports it or copied across volumes.
- `files-<date>.json` records the size and SHA-256 of the dump and each referenced bundle. The service publishes this manifest last, after checking the bytes.

The scheduler expires sets 30 days after manifest creation. A legacy manifest that only identifies a date expires 30 days after the end of that date in Jakarta. The scheduler hides expired sets and retries incomplete cleanup from their `.json.expired` markers. Use `hub logs worker web` to check the scheduler owner, backup pending count, queue age and job duration. Publication failures retry after 30 minutes.

An updated Owner's Console pulls the newest set every six hours and on **Settings → Backups → Pull now**. It applies the same age rule during pull attempts to dated sets under `%APPDATA%\KEMXTRI Console\server-backups\`. Shared bundle files remain available for retained sets and for the live mirror. Mirror cleanup uses an inventory checksum verified across all pages from Core. Older servers can still supply files during a pull. Encrypt separate recovery copies and apply their retention in the destination storage using the original backup time. [Encrypted archive](F01-05-REHEARSAL.md#arsip-terenkripsi-untuk-latihan)

### Local API timing retention

Core emits request ID, status, duration and `occurred_at_ms` for API timing. Test retention in a private directory with `python -I tests/contract/fixtures/f01-10/verify-log-retention.py`. To exercise ingestion, pass a finite batch of timing lines from an isolated API to `python -I infra/deployment/prod/retain-api-timings.py <scratch>/timings.db --ingest`. Omit `--ingest` to sweep the stored timings without reading input. The SQLite store only accepts the timing fields and ages them by event time. Use deployment-specific log lifecycle controls for Docker, Caddy and any external collector. This helper runs only when invoked.

### Restore

For a recovery drill use the [isolated restore rehearsal](F01-05-REHEARSAL.md#pemulihan-database-dan-bundle). For an operational restore, choose a completed backup date. Restoring replaces the database with that day's contents. On a new VPS, complete the first deployment so the PostgreSQL roles and volumes exist. Run these steps in one Bash session and hold the release lock through verification and restart. Set `release_tools` to the absolute path of the directory containing this runbook and `verify-backup.py` on the recovery host.

```bash
set -euo pipefail
cd /opt/kemxtri
umask 077
exec 9>deploy.lock
flock -n 9
test ! -e deploy.recovery
test ! -e deploy.pending
hash=$(sed -n '3p' deploy.verified)
[[ $hash =~ ^[a-f0-9]{64}$ ]]
if [ -f deploy.restore ]; then test "$(cat deploy.restore)" = "$hash"; fi
layout="deploy/layouts/$hash.json"
printf '%s  %s\n' "$hash" "$layout" | sha256sum --check
hub() { docker compose -p kemxtri-prod --env-file /dev/null -f "$layout" "$@"; }

day=YYYY-MM-DD
source_dir=/opt/kemxtri/restore
mkdir -p "$source_dir/files"
```

For an off-server restore, upload the chosen dump and manifest from the Owner's `server-backups` folder to `$source_dir` and its `files` folder to `$source_dir/files`. To recover from this VPS's own archive, collect the dated set from the web volume instead.

```sh
hub cp "web:/data/backups/kemxtri-$day.dump" "$source_dir/"
hub cp "web:/data/backups/files-$day.json" "$source_dir/"
hub cp "web:/data/backups/files-$day/." "$source_dir/files/"
```

Check the dump and the required bundle bytes before stopping the service. Run this step with either source.

```sh
bundles=$(python3 "$release_tools/verify-backup.py" "$source_dir" "$day" --bundle-list)
```

For a restore within the same schema version, stop Core API and Worker, restore the bundle files, then restore the database in one transaction. The `kemxtri` bootstrap login can reapply the original object ownership so the service login can use its schemas. For an older schema version, continue with [cross-version rollback](#roll-back-across-database-versions).

```bash
printf '%s\n' "$hash" > deploy.restore
for service in worker web; do
  ids=$(docker ps -q --filter label=com.docker.compose.project=kemxtri-prod \
    --filter label=com.docker.compose.oneoff=False \
    --filter "label=com.docker.compose.service=$service")
  if [ -n "$ids" ]; then
    mapfile -t containers <<< "$ids"
    docker container stop --signal SIGINT --timeout 300 "${containers[@]}"
  fi
done
printf '%s\n' "$bundles" | hub run -T --rm --no-deps --user root --volume "$source_dir/files:/restore-files:ro" --entrypoint sh web -ec '
  mkdir -p /data/files/bundles
  while IFS= read -r bundle; do
    if [ -n "$bundle" ]; then cp --remove-destination "/restore-files/$bundle" /data/files/bundles/; fi
  done
  chown -R 1000:1000 /data/files/bundles
'
hub cp "$source_dir/kemxtri-$day.dump" postgres:/tmp/restore.dump
hub exec -T postgres pg_restore -U kemxtri -d kemxtri --clean --if-exists --single-transaction /tmp/restore.dump
hub run --rm --no-deps web verify-files
hub up -d --wait
rm -f deploy.restore
```

`verify-files` reports the bundle count and must report zero damaged or missing files before restart. Sign in and check a project from the restored date, then release the lock with `flock -u 9`. If the restore stops before a verified restart, `deploy.restore` blocks ordinary releases. Resume the restore against the recorded layout to complete it.

### Roll back across database versions

Stop Core API and Worker before restoring into a fresh database and a separate bundle volume. Keep the current database and volume together for reconciling writes committed after the backup. Use the locally available Hub image that matches the dump's migration history. Roll back across schema versions only after deciding how to reconcile post-backup writes.

`deploy.pending` identifies the checkout that attempted the transition. During recovery from that attempt, use the active layout in `deploy.verified` as the target. After a verified release, use the previous layout as the target. In a Bash session, keep the release lock through recovery. Set `source_dir` and `day` to the verified snapshot. Set `release_tools` to the absolute path of the directory containing this runbook and `verify-backup.py` on the recovery host.

```bash
set -euo pipefail
cd /opt/kemxtri
umask 077
exec 9>deploy.lock
flock -n 9
if [ -f deploy.pending ]; then
  target_hash=$(sed -n '3p' deploy.verified)
else
  target_hash=$(sed -n '4p' deploy.verified)
fi
[[ $target_hash =~ ^[a-f0-9]{64}$ ]]
target_layout="deploy/layouts/$target_hash.json"
printf '%s  %s\n' "$target_hash" "$target_layout" | sha256sum --check
hub() { docker compose -p kemxtri-prod --env-file /dev/null -f "$target_layout" "$@"; }
bundles=$(python3 "$release_tools/verify-backup.py" "$source_dir" "$day" --bundle-list)

printf '%s\n' "$target_hash" > deploy.recovery
for service in worker web; do
  ids=$(docker ps -q --filter label=com.docker.compose.project=kemxtri-prod \
    --filter label=com.docker.compose.oneoff=False \
    --filter "label=com.docker.compose.service=$service")
  if [ -n "$ids" ]; then
    mapfile -t containers <<< "$ids"
    docker container stop --signal SIGINT --timeout 300 "${containers[@]}"
  fi
done
hub cp "$source_dir/kemxtri-$day.dump" postgres:/tmp/restore.dump
hub exec -T postgres createdb -U kemxtri --template=template0 kemxtri_rollback
hub exec -T postgres pg_restore -U kemxtri -d kemxtri_rollback --exit-on-error --single-transaction /tmp/restore.dump
hub exec -T postgres psql -U kemxtri -d kemxtri_rollback -v ON_ERROR_STOP=1 <<'SQL'
GRANT CREATE ON DATABASE kemxtri_rollback TO kemxtri_server;
GRANT CREATE ON SCHEMA public TO kemxtri_server;
DO $$
BEGIN
    IF NOT (has_database_privilege('kemxtri_server', current_database(), 'CREATE')
            AND has_schema_privilege('kemxtri_server', 'public', 'CREATE')) THEN
        RAISE EXCEPTION 'kemxtri_server lacks migration privileges on the rollback database';
    END IF;
END;
$$;
SQL
```

Export `ROLLBACK_IMAGE` with that image reference, `ROLLBACK_DATABASE_URL` with the service login URL for `kemxtri_rollback`, and `ROLLBACK_VOLUME` with a new volume name for this restore. For a Core release with Worker-owned scheduling, also export `ROLLBACK_SCHEDULE_OWNER=worker` and `ROLLBACK_WORKER_IMAGE` with its matching local Worker image. Leave the schedule owner at `api` when restoring a Hub release that owns its own jobs. Save an override for the restored deployment.

```sh
docker image inspect "$ROLLBACK_IMAGE" >/dev/null
if docker volume ls --format '{{.Name}}' | grep -Fx -- "$ROLLBACK_VOLUME"; then
  echo 'Choose a fresh rollback bundle volume.' >&2
  exit 1
fi
rollback_override="$PWD/deploy/recovery-override.yaml"
cat > "$rollback_override" <<'YAML'
services:
  web:
    image: ${ROLLBACK_IMAGE:?Set ROLLBACK_IMAGE}
    pull_policy: never
    environment:
      DATABASE_URL: ${ROLLBACK_DATABASE_URL:?Set ROLLBACK_DATABASE_URL}
      DATA_DIR: /data
      KEMXTRI_SCHEDULE_OWNER: ${ROLLBACK_SCHEDULE_OWNER:-api}
    volumes:
      - rollback_data:/data
  worker:
    profiles: [rollback-worker]
    image: ${ROLLBACK_WORKER_IMAGE:-kemxtri-rollback-worker:unset}
    pull_policy: never
    environment:
      DATABASE_URL: ${ROLLBACK_DATABASE_URL:?Set ROLLBACK_DATABASE_URL}
      DATA_DIR: /data
      KEMXTRI_SCHEDULE_OWNER: ${ROLLBACK_SCHEDULE_OWNER:-api}
    volumes:
      - rollback_data:/data
volumes:
  rollback_data:
    name: ${ROLLBACK_VOLUME:?Set ROLLBACK_VOLUME}
YAML
hub_rollback() { hub -f "$rollback_override" "$@"; }

hub_rollback up -d --no-build --pull never --wait postgres
printf '%s\n' "$bundles" | hub_rollback run -T --rm --no-deps --user root --volume "$source_dir/files:/restore-files:ro" --entrypoint sh web -ec '
  mkdir -p /data/files/bundles
  while IFS= read -r bundle; do
    if [ -n "$bundle" ]; then cp --remove-destination "/restore-files/$bundle" /data/files/bundles/; fi
  done
  chown -R 1000:1000 /data/files/bundles
'
hub_rollback run --rm --no-deps web verify-files
recovery_layout=$(mktemp deploy/.recovery-layout.XXXXXX)
if [ "${ROLLBACK_SCHEDULE_OWNER:-api}" = worker ]; then
  docker image inspect "$ROLLBACK_WORKER_IMAGE" >/dev/null
  hub_rollback --profile rollback-worker config --format json > "$recovery_layout"
  mv -T "$recovery_layout" deploy/recovery.compose.json
  hub_rollback --profile rollback-worker up -d --no-deps --no-build --wait web worker
else
  hub_rollback config --format json > "$recovery_layout"
  mv -T "$recovery_layout" deploy/recovery.compose.json
  hub_rollback up -d --no-deps --no-build --wait web
fi
hub_rollback up -d --no-deps --no-build --pull never --wait caddy
```

Check sign-in and a project from the restored date. Use `deploy/recovery.compose.json` with `docker compose -p kemxtri-prod --env-file /dev/null -f deploy/recovery.compose.json` while recovery is active. Add `--profile rollback-worker` when the Worker owns scheduling. The layout is private because it contains runtime credentials.

The `deploy.recovery` marker blocks ordinary deploy and rollback. Before clearing it, take a verified backup of the active recovery database and bundle volume. Reconcile earlier writes and adopt the recovered data in the database and volume that the next release will use. Verify the selected database and mount against the next release's rendered configuration, then clear the marker under the release lock. If this recovery superseded an unfinished same-version restore, clear `deploy.restore` at the same point.

## Local development

Use Node 26, pnpm 11 and Rust 1.100.0 for release verification. Follow the [Core local setup](../../services/core/api/README.md) for PostgreSQL, the server environment and the development terminals (`cargo run -p kemxtri-api`, `pnpm --filter @kemxtri/web-organizer dev` and `pnpm --filter @kemxtri/web-main dev`). Point `DATA_DIR` at a scratch directory. With local HTTP origins and empty Resend values, run the Worker with `HUB_LOCAL_MAIL_DIR` set to capture fixture verification, reset and invitation links, as described in [local account links](../../services/core/api/README.md#local-account-links).

For a local Compose check, use the isolated settings in the [F01-05 rehearsal](F01-05-REHEARSAL.md#isolasi-dan-probe). Set `stage_env` to the scratch env file and run from the checkout.

```sh
stage() { docker compose -p kemxtri-f0105-stage --env-file "$stage_env" -f infra/deployment/prod/compose.yaml "$@"; }
stage build
stage up -d --wait postgres
stage run --rm --no-deps web migrate
stage up -d --wait
```

Caddy uses its local CA for `*.localhost`. The HTTPS check can use the root certificate at `/data/caddy/pki/authorities/local/root.crt` in the Caddy container. Only Caddy publishes ports.

- [Docker Engine installation for Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https)
