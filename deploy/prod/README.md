# KEMXTRI Hub deployment

## First deployment

1. Provision a Hostinger KVM 2 VPS with Ubuntu 24.04 LTS. Set the DNS A records of the marketplace domain (for example `example.com`) and the organizer domain (for example `organizer.example.com`) to the VPS IPv4 address.
2. From the VPS console as root, copy over [setup-vps.sh](setup-vps.sh) and the dev PC's SSH **public** key. Run `bash setup-vps.sh /path/to/dev-pc-key.pub`. Open a second connection as `kemxtri` using that key and verify it works before closing the VPS console.
3. As `kemxtri`, create `/opt/kemxtri/.env` from [.env.example](.env.example) and set its permissions to `600`. Use the two public HTTPS origins and domains and distinct PostgreSQL passwords. For verification and password reset emails, use a Resend API key and a verified sender. To offer Google sign-in, set both Google values and register `https://<organizer-domain>/api/auth/callback/google` with the OAuth client.
4. On the dev PC, create `deploy/prod/.env.deploy` with `DEPLOY_HOST` set to the VPS hostname or IPv4 address and `ORGANIZER_DOMAIN` set to the same organizer hostname as on the VPS. Connect with SSH once to verify the VPS host key. From a clean branch, run `pnpm prod:deploy`. The command ships the current commit over SSH, builds and restarts the containers, and checks HTTPS readiness.
5. Open the dashboard at the organizer origin to confirm it loads. Console needs no token: it signs in to the server like every other client, and it publishes organizer prices through the server's API.

The organizer's profiles and published price tables live in PostgreSQL on the separate `pgdata` volume, with accounts, sessions and Hub data. The `prod_data` volume holds `DATA_DIR` (`/data`): the file store under `files/` and, from hub stage 6, `backups/`. The `web` container is one Rust process that serves the frontend, the API and sign-in. Caddy stores its certificates separately. The server backs itself up every night (see [Backups](#backups-and-restore)).

For the real move from the one-PC app (import, installers, first sign-in) follow the ordered runbook in [GO-LIVE.md](GO-LIVE.md).

## Create the first Owner

Run this from the deployment checkout after the web service is ready.

```sh
docker compose --env-file /opt/kemxtri/.env -f deploy/prod/compose.yaml exec web \
  kemxtri-core-api create-owner --email owner@example.com --name "Shop Owner"
```

The command creates a verified internal Owner and prints the generated password once. Save it securely before closing the terminal. A one-step import can also create the first Owner with `--owner-email` and `--owner-name`.

## Backups and restore

Every night from 02:00 Asia/Jakarta the `web` service takes a PostgreSQL snapshot and saves three items in `/data/backups/` on the `prod_data` volume.

- `kemxtri-<date>.dump` contains the whole database in PostgreSQL custom format.
- `files-<date>/` holds the exact Studio bundles referenced by that snapshot, including versions that Studio subsequently removes. Bundles are hard-linked when the file system supports it or copied across volumes.
- `files-<date>.json` records the size and SHA-256 of the dump and each referenced bundle. The service publishes this manifest last, after checking the bytes.

The server keeps the latest 14 sets. Check `docker compose logs web` for failures. The job retries after 30 minutes. An Owner's Console pulls the newest set every six hours and on **Settings → Backups → Pull now**. It keeps up to 14 dated sets in `%APPDATA%\KEMXTRI Console\server-backups\`, with bundles shared across dates in `files\`. This folder is the off-server recovery copy.

### Restore

Choose a completed backup date. Restoring replaces the Hub database with that day's contents. On a new VPS, complete the first deployment so the PostgreSQL roles and volumes exist. Run the following commands on the VPS, in one shell.

```sh
set -eu
cd /opt/kemxtri/src
hub() { docker compose --env-file /opt/kemxtri/.env -f deploy/prod/compose.yaml "$@"; }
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
python3 - "$source_dir" "$day" <<'PY'
import hashlib, json, re, sys
from pathlib import Path
root, day = Path(sys.argv[1]), sys.argv[2]
manifest = json.loads((root / f"files-{day}.json").read_bytes())
dump = f"kemxtri-{day}.dump"
if manifest["dump"] != dump:
    sys.exit("The dump and manifest dates differ")
def check(path, size, sha):
    with path.open("rb") as file:
        if path.stat().st_size != size or hashlib.file_digest(file, "sha256").hexdigest() != sha:
            sys.exit(f"Backup verification failed for {path}")
check(root / dump, manifest["dumpSize"], manifest["dumpSha256"])
for entry in manifest["files"]:
    sha = entry["sha256"]
    if not re.fullmatch("[0-9a-f]{64}", sha):
        sys.exit("Invalid bundle name in manifest")
    check(root / "files" / f"{sha}.kemxtri", entry["size"], sha)
print(f"Verified {dump} and {len(manifest['files'])} bundle(s)")
PY
```

For a restore within the same schema version, stop Hub writes, restore the bundle files, then restore the database in one transaction. The `kemxtri` bootstrap login can reapply the original object ownership so the service login can use its schemas. For an older schema version, continue with [cross-version rollback](#roll-back-across-database-versions).

```sh
hub stop web
hub run --rm --no-deps --user root --volume "$source_dir/files:/restore-files:ro" --entrypoint sh web -ec '
  mkdir -p /data/files/bundles
  cp -a --remove-destination /restore-files/. /data/files/bundles/
  chown -R 1000:1000 /data/files/bundles
'
hub cp "$source_dir/kemxtri-$day.dump" postgres:/tmp/restore.dump
hub exec -T postgres pg_restore -U kemxtri -d kemxtri --clean --if-exists --single-transaction /tmp/restore.dump
hub run --rm --no-deps web verify-files
hub start web
```

`verify-files` reports the bundle count and must report zero damaged or missing files before restart. Sign in and check a project from the restored date.

### Roll back across database versions

Stop Hub writes and restore into a fresh database and a separate bundle volume. Keep the current database and volume together for reconciling writes committed after the backup. Use the locally available Hub image that matches the dump's migration history.

```sh
hub stop web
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

Export `ROLLBACK_IMAGE` with that image reference, `ROLLBACK_DATABASE_URL` with the service login URL for `kemxtri_rollback`, and `ROLLBACK_VOLUME` with a new volume name for this restore. Save an override for the restored deployment.

```sh
docker image inspect "$ROLLBACK_IMAGE" >/dev/null
rollback_override="$PWD/rollback-web.yaml"
cat > "$rollback_override" <<'YAML'
services:
  web:
    image: ${ROLLBACK_IMAGE:?Set ROLLBACK_IMAGE}
    pull_policy: never
    environment:
      DATABASE_URL: ${ROLLBACK_DATABASE_URL:?Set ROLLBACK_DATABASE_URL}
      DATA_DIR: /data
    volumes:
      - rollback_data:/data
volumes:
  rollback_data:
    name: ${ROLLBACK_VOLUME:?Set ROLLBACK_VOLUME}
YAML
hub_rollback() { hub -f "$rollback_override" "$@"; }

hub_rollback run --rm --no-deps --user root --volume "$source_dir/files:/restore-files:ro" --entrypoint sh web -ec '
  mkdir -p /data/files/bundles
  cp -a /restore-files/. /data/files/bundles/
  chown -R 1000:1000 /data/files/bundles
'
hub_rollback run --rm --no-deps web verify-files
hub_rollback up -d --no-deps --no-build --force-recreate web
```

Check sign-in and a project from the restored date. Use the saved override for subsequent Compose commands on this deployment until the database, bundle volume, and image configuration have been adopted together.

## Local development

Use Node 26, pnpm 11 and Rust 1.92. Follow the [Core local setup](../../services/core/api/README.md) for PostgreSQL, the server environment and the development terminals (`cargo run -p kemxtri-core-api`, `pnpm --filter organizer dev` and `pnpm --filter main dev`). Point `DATA_DIR` at a scratch directory. Leave the Resend values blank to read verification or reset links in the server terminal.

For a local Compose check, make a scratch copy of the env file with `MARKETPLACE_DOMAIN=localhost`, `ORGANIZER_DOMAIN=organizer.localhost`, `MARKETPLACE_ORIGIN=https://localhost` and `ORGANIZER_ORIGIN=https://organizer.localhost`. Run `docker compose --env-file <scratch-env> -f deploy/prod/compose.yaml up --build`. Caddy uses its local CA for localhost. The HTTPS check can use the root certificate at `/data/caddy/pki/authorities/local/root.crt` in the Caddy container. Expected ingress is `https://localhost/api/health`. Only Caddy publishes ports.

- [Docker Engine installation for Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https)
