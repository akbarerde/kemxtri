# KEMXTRI organizer portal deployment

## First deployment

1. Provision a Hostinger KVM 2 VPS with Ubuntu 24.04 LTS. Set the portal domain's DNS A record to the VPS IPv4 address.
2. From the VPS console as root, copy over [setup-vps.sh](setup-vps.sh) and the dev PC's SSH **public** key. Run `bash setup-vps.sh /path/to/dev-pc-key.pub`. Open a second connection as `kemxtri` using that key and verify it works before closing the VPS console.
3. As `kemxtri`, create `/opt/kemxtri/.env` from [.env.example](.env.example) and set its permissions to `600`. Use the public HTTPS origin, the internal engine URL, and a random Better Auth secret. Keep the same secret across deploys. For verification and password reset emails, use a Resend API key and a verified sender. To offer Google sign-in, set both Google values and register `https://<domain>/api/auth/callback/google` with the OAuth client.
4. On the dev PC, create `deploy/portal/.env.deploy` with `DEPLOY_HOST` set to the VPS hostname or IPv4 address and `PORTAL_DOMAIN` set to the same hostname as on the VPS. Connect with SSH once to verify the VPS host key. From a clean branch, run `pnpm portal:deploy`. The command ships the current commit over SSH, builds and restarts the containers, and checks HTTPS readiness.
5. On the VPS, issue the Console device token.

   ```sh
   cd /opt/kemxtri/src
   export PORTAL_ENV_FILE=/opt/kemxtri/.env
   docker compose --env-file "$PORTAL_ENV_FILE" -f deploy/portal/compose.yaml exec web node scripts/device-token.ts console
   ```

   Paste the displayed token and the HTTPS origin into **Settings → Portal** in Console, enable sync, save, and test the connection. Issuing another token with the same label revokes the previous one.

The portal's SQLite DB and uploads are on the `portal_data` volume. The web process writes a daily snapshot at 02:00 Jakarta time. Console pulls the newest missing snapshot and retains up to 14 under `portal-backups`. Caddy stores its certificates separately.

## Local development

Use Node 26 and pnpm 11. Point `PORTAL_DATA_DIR` at a scratch directory, set `PORTAL_ORIGIN=http://localhost:3001`, `SERVER_URL=http://127.0.0.1:8080`, and a development `BETTER_AUTH_SECRET` of at least 32 characters. Set `DATABASE_URL` for the server. Run `cargo run -p kemxtri-server` and `pnpm --filter main dev` in separate terminals. Export the same web settings when running the device-token script from `apps/web/main`. Leave Resend values blank to read verification or reset links in the development server's terminal.

For a local Compose check, make a scratch copy of the env file with `PORTAL_DOMAIN=localhost` and `PORTAL_ORIGIN=https://localhost`. Pass the scratch file both as `--env-file` and as the value of `PORTAL_ENV_FILE`. Run `docker compose --env-file <scratch-env> -f deploy/portal/compose.yaml up --build`. Caddy uses its local CA for localhost. The HTTPS check can use the root certificate at `/data/caddy/pki/authorities/local/root.crt` in the Caddy container. Expected ingress is `https://localhost/api/health`. The server has no host port.

- [Docker Engine installation for Ubuntu](https://docs.docker.com/engine/install/ubuntu/)
- [Caddy automatic HTTPS](https://caddyserver.com/docs/automatic-https)
