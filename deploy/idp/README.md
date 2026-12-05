# KEMXTRI identity provider

Self-hosted Zitadel v4.21.0 for F01-06. The decision and sizing are in
[SELF-HOSTED-IDP.md](../../docs/reference/f01-06/SELF-HOSTED-IDP.md). Nothing
here has been deployed to a server yet: the production VPS is not purchased.

| File | Purpose |
| --- | --- |
| `compose.yaml` | PostgreSQL, provider, login UI and the revocation adapter, in project `kemxtri-idp` |
| `init-db.sql` | Creates the unprivileged database owner on an empty volume |
| `idp.caddy` | Host block for the production Caddy |
| `revocation-adapter.mjs` | Reads security events and revokes Core sessions |
| `backup.sh`, `restore-check.sh`, `compose.restore.yaml` | Encrypted backup and isolated restore check |
| `lab/` | Loopback-only overrides for local tests with synthetic data |

## First start on a server

1. Copy `.env.example` to a private file (mode 600) and fill it in. Choose the
   domain once: passkeys are bound to it.
2. Create the secrets directory (mode 700). Write 32 random characters without a
   newline to `zitadel-masterkey`, for example
   `openssl rand -hex 16 | tr -d '\n'`. Store a copy off the host. It cannot be
   changed, and backups cannot be read without it.
3. Create empty `zitadel-viewer-token` and `oidc-revocation` files, then start
   the provider:
   `docker compose --env-file <env> -f compose.yaml up -d --wait`.
4. Publish the host through the production Caddy: attach the Caddy container to
   the `kemxtri-idp-edge` network, set `IDP_DOMAIN` for it and load
   `idp.caddy`. The production release script does not include this yet; add it
   as part of the server go-live so a release does not remove it.
5. Sign in to the console as the first administrator, change the password, add a
   second administrator and require multi-factor sign-in for both.

## Provider configuration

- One project with three applications: a confidential web application for Main,
  Organizer and Team, and two public user-agent applications (PKCE) for Console
  and Studio. Every redirect URI is `https://<app host>/api/auth/oidc/callback`;
  Console and Studio use the Organizer host. Post-logout URIs are the app roots.
- Set `OIDC_TRUSTED_AUDIENCES` to the project ID and the three client IDs.
- Require email verification. Configure the SMTP provider and send a test mail.
- Add Google with account creation allowed and automatic linking **off**.
- Revocation adapter: create a service user with the instance role
  `IAM_OWNER_VIEWER`, write its token to `zitadel-viewer-token`, write the value
  of `OIDC_REVOCATION_SECRET` to `oidc-revocation`, then
  `docker compose --env-file <env> -f compose.yaml --profile adapter up -d --wait`.

The adapter polls every 5 seconds and forwards password changes, deactivation,
locking, removal and removed sign-in methods. Its cursor only advances after
Core accepts every event, so an outage delays revocation without losing it.
Signing out is deliberately not forwarded: it would end the other applications'
sessions. A sign-in made within seconds after a password change can be revoked
once more; the person signs in again. To end every session of one person by
hand, deactivate and reactivate the provider user.

## Backup

Run nightly as the deployment user:

```sh
IDP_ENV_FILE=/etc/kemxtri/idp.env IDP_BACKUP_DIR=/var/backups/kemxtri-idp \
IDP_AGE_RECIPIENT=age1... sh backup.sh
```

The archive holds the database dump, role definitions, the image identity, the
login UI token and checksums, encrypted for the owner's `age` key. Copy it to
the owner's computer. The masterkey is stored separately and never in the
archive.

## Restore

Check a backup monthly and before every upgrade. This starts an isolated copy
without a route out, verifies checksums and row counts, and removes it again:

```sh
IDP_ENV_FILE=/etc/kemxtri/idp.env sh restore-check.sh <archive> <age identity file>
```

Set `IDP_KEEP=true` to keep the copy and confirm that a synthetic account can
sign in, which proves the masterkey matches.

To recover the real provider: stop the project, keep the damaged volumes, run the
same restore steps into new volumes of project `kemxtri-idp`, then stop the
adapter, set the `cursor` in its state file back to the time of the dump and
start it again so later events are applied once more. Changes made at the
provider after the dump are lost and must be repeated.

## Monitoring

| Signal | Alert when |
| --- | --- |
| `https://<idp>/.well-known/openid-configuration` and Core `/api/health`, from outside the host | two failures in a row |
| Container health (provider, login UI, PostgreSQL, adapter) | unhealthy or restarting |
| Adapter health (cursor checked within 5 minutes) | unhealthy |
| Newest backup | older than 26 hours |
| Disk and memory | disk 75% and 85%, available memory under 800 MB |
| Certificate, mail delivery, login token expiry | under 14 days, any failure, under 30 days |

Logs must not contain tokens, codes, reset links or secrets.

## Upgrade

Read the release notes, take and check a backup, change both image tags
together, then `up -d --wait`. Going back requires the backup taken before the
upgrade.
