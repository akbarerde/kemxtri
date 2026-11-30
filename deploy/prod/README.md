# KEMXTRI Hub deployment

## First deployment

1. Provision a Hostinger KVM 2 VPS with Ubuntu 24.04 LTS. Set the DNS A records of the marketplace domain (for example `example.com`) and the organizer domain (for example `organizer.example.com`) to the VPS IPv4 address.
2. From the VPS console as root, copy over [setup-vps.sh](setup-vps.sh) and the dev PC's SSH **public** key. Run `bash setup-vps.sh /path/to/dev-pc-key.pub`. Open a second connection as `kemxtri` using that key and verify it works before closing the VPS console.
3. As `kemxtri`, create `/opt/kemxtri/.env` from [.env.example](.env.example) and set its permissions to `600`. Use the two public HTTPS origins and domains and distinct PostgreSQL passwords. For verification and password reset emails, use a Resend API key and a verified sender. To offer Google sign-in, set both Google values and register `https://<organizer-domain>/api/auth/callback/google` with the OAuth client.
4. On the dev PC, create `deploy/prod/.env.deploy` with `DEPLOY_HOST` set to the VPS hostname or IPv4 address and `ORGANIZER_DOMAIN` set to the same organizer hostname as on the VPS. Connect with SSH once to verify the VPS host key. From a clean branch, run `pnpm prod:deploy`. The command ships the current commit over SSH, builds and restarts the containers, and checks HTTPS readiness.
5. Open the dashboard at the organizer origin to confirm it loads. Console needs no token: it signs in to the server like every other client, and it publishes organizer prices through the server's API.

The organizer's profiles and published price tables live in PostgreSQL on the separate `pgdata` volume, with accounts, sessions and Hub data. The `prod_data` volume holds `DATA_DIR` (`/data`): the file store under `files/` and, from hub stage 6, `backups/`. The `web` container is one Rust process that serves the frontend, the API and sign-in. Backups move to PostgreSQL dumps in hub stage 6; until then the database is not backed up by the server. Caddy stores its certificates separately.

## Create the first Owner

Run this from the deployment checkout after the web service is ready.

```sh
docker compose --env-file /opt/kemxtri/.env -f deploy/prod/compose.yaml exec web \
  kemxtri-server create-owner --email owner@example.com --name "Shop Owner"
```

The command creates a verified internal Owner and prints the generated password once. Save it securely before closing the terminal.

## Local development

Use Node 26, pnpm 11 and Rust 1.92. Follow the [Hub local setup](../../apps/web/main/services/README.md) for PostgreSQL, the server environment and the development terminals (`cargo run -p kemxtri-server`, `pnpm --filter organizer dev` and `pnpm --filter main dev`). Point `DATA_DIR` at a scratch directory. Leave the Resend values blank to read verification or reset links in the server terminal.

For a local Compose check, make a scratch copy of the env file with `MARKETPLACE_DOMAIN=localhost`, `ORGANIZER_DOMAIN=organizer.localhost`, `MARKETPLACE_ORIGIN=https://localhost` and `ORGANIZER_ORIGIN=https://organizer.localhost`. Run `docker compose --env-file <scratch-env> -f deploy/prod/compose.yaml up --build`. Caddy uses its local CA for localhost. The HTTPS check can use the root certificate at `/data/caddy/pki/authorities/local/root.crt` in the Caddy container. Expected ingress is `https://localhost/api/health`. Only Caddy publishes ports.

- [Docker Engine installation for Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https)
