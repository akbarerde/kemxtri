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
  kemxtri-server create-owner --email owner@example.com --name "Shop Owner"
```

The command creates a verified internal Owner and prints the generated password once. Save it securely before closing the terminal. A one-step import can also create the first Owner with `--owner-email` and `--owner-name`.

## Backups and restore

Every night from 02:00 Asia/Jakarta the `web` container writes to `/data/backups/` (the `prod_data` volume):

- `kemxtri-<date>.dump`: `pg_dump -Fc` of the whole database, one consistent snapshot even while people work;
- `files-<date>.json`: the SHA-256 and size of every file in the file store, listed **after** the dump so every file the dump refers to is on it.

Fourteen of each are kept. An Owner's Console pulls the newest pair and every file it does not have yet into `%APPDATA%\KEMXTRI Console\server-backups\` (Settings → Backups → **Pull now**; automatically every six hours). Keep that PC's copy: it is the off-server backup. A failed backup is logged by the `web` container (`docker compose logs web`) and tried again after 30 minutes.

To check that backups work right after a deploy, without waiting for the night:

```sh
docker compose --env-file /opt/kemxtri/.env -f deploy/prod/compose.yaml exec web sh -c 'pg_dump -Fc "$DATABASE_URL" -f /tmp/check.dump && ls -l /tmp/check.dump && rm /tmp/check.dump'
```

### Restore

Use the newest `kemxtri-<date>.dump` and its files. They are on the VPS in `/data/backups/` and in the Owner's `server-backups` folder. Run from `/opt/kemxtri/src`, with `C="docker compose --env-file /opt/kemxtri/.env -f deploy/prod/compose.yaml"`:

1. Stop the web server (PostgreSQL keeps running): `$C stop web`
2. Restore the database. `--clean` drops what is there first; `--role` makes the restored objects belong to the server's login:
   ```sh
   $C cp /path/to/kemxtri-<date>.dump postgres:/tmp/restore.dump
   $C exec postgres pg_restore -U kemxtri -d kemxtri --clean --if-exists --no-owner --role=kemxtri_server --single-transaction /tmp/restore.dump
   ```
3. Copy the files back by SHA-256. A file is `<sha256>.kemxtri` and goes into `/data/files/bundles/`. On a new VPS copy them all from the Owner's `server-backups\files` folder; on the same VPS the file store is usually intact already.
   ```sh
   $C run --rm --no-deps --user root --entrypoint mkdir web -p /data/files/bundles
   $C cp ./files/. web:/data/files/bundles/
   $C run --rm --no-deps --user root --entrypoint chown web -R 1000:1000 /data/files
   ```
4. Check that every project bundle the database knows has its file: `$C run --rm --no-deps web verify-files` (it prints how many are damaged or missing and exits non-zero if any).
5. Start: `$C start web`, then open the dashboard and sign in.

A restore was tested on a scratch container: a dump taken while a script wrote through the API restored cleanly, and the verification report of the untouched modules showed 0 differences.

## Local development

Use Node 26, pnpm 11 and Rust 1.92. Follow the [Hub local setup](../../apps/web/main/services/README.md) for PostgreSQL, the server environment and the development terminals (`cargo run -p kemxtri-server`, `pnpm --filter organizer dev` and `pnpm --filter main dev`). Point `DATA_DIR` at a scratch directory. Leave the Resend values blank to read verification or reset links in the server terminal.

For a local Compose check, make a scratch copy of the env file with `MARKETPLACE_DOMAIN=localhost`, `ORGANIZER_DOMAIN=organizer.localhost`, `MARKETPLACE_ORIGIN=https://localhost` and `ORGANIZER_ORIGIN=https://organizer.localhost`. Run `docker compose --env-file <scratch-env> -f deploy/prod/compose.yaml up --build`. Caddy uses its local CA for localhost. The HTTPS check can use the root certificate at `/data/caddy/pki/authorities/local/root.crt` in the Caddy container. Expected ingress is `https://localhost/api/health`. Only Caddy publishes ports.

- [Docker Engine installation for Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https)
