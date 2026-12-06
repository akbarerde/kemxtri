# KEMXTRI identity provider

Self-hosted Zitadel v4.21.0 for F01-06. The decision and sizing are in
[SELF-HOSTED-IDP.md](../reference/f01-06/SELF-HOSTED-IDP.md). Nothing
here has been deployed to a server yet: the production VPS is not purchased.
Acceptance on a real server is the gate [G-VPS](../business/TASKS.md#g-vps). It
must pass before the pilot cutover and before any production deployment.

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
3. Create empty `zitadel-viewer-token` and `oidc-revocation` files with mode 644
   (`install -m 644 /dev/null <file>`), keep `zitadel-masterkey` at 600, then
   start the provider:
   `docker compose --env-file <env> -f compose.yaml up -d --wait`. Compose mounts
   each secret file with its host owner and mode. The adapter runs as root
   without capabilities, so it cannot read another user's mode 600 file. The mode
   700 directory keeps other host users out.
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
- Email verification is enforced by `EMAIL_VERIFICATION` on the login service in
  `compose.yaml`. Configure the SMTP provider and send a test mail.
- **Turn off the provider's own invitation notification.** Product decision of 6 December 2026: KEMXTRI sends internal staff invitations itself, through Resend from the Worker, using KEMXTRI's templates and sender domain (see [O-16](../evidence/O-16-RESEND-NOTIFICATIONS.md#kepemilikan-email-saat-transisi-oidc)). Disable the provider's invitation and initial-user notifications in the instance and the login-service settings so one invitation produces one email. Keep the provider's mail only for what KEMXTRI does not send (provider-owned verification and reset for accounts that have moved to it) and check that no flow is sent twice.
- Signing out of an application ends the Core session at once. The provider then
  asks the person to pick the account whose provider session should end. Core
  requests a fresh sign-in and rejects an older authentication time, so a skipped
  confirmation does not sign anyone in again.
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

The Events API returns at most 1000 events and cannot page within one time. If
more matching events than that share a time, the adapter logs
`Event page did not advance at <time>` and turns unhealthy. End every Core session
(SQL in step 3 under Recovering the running provider), then move its cursor
two minutes past that time:

```sh
compose() { docker compose -p kemxtri-idp --env-file <env> -f compose.yaml --profile adapter "$@"; }
compose stop revocation-adapter
compose run --rm --no-deps revocation-adapter node -e \
  'require("fs").writeFileSync("/state/cursor.json", JSON.stringify({ cursor: process.argv[1], checkedAt: process.argv[1] }))' \
  '<time plus two minutes, such as 2026-01-31T10:02:00Z>'
compose up -d --wait revocation-adapter
```

## Local lab

Plain HTTP on loopback with synthetic data. Use a new project name, a private env
file (`IDP_DOMAIN=127.0.0.1`, `IDP_PUBLIC_URL=http://127.0.0.1:<port>`,
`IDP_EXTERNAL_SECURE=false`) and remove the volumes afterwards.

1. `docker compose -p <project> --env-file <env> -f compose.yaml -f lab/compose.lab.yaml up -d --wait`
2. Copy `/zitadel/bootstrap/operator.pat` from `zitadel-api` into a private
   folder and run `lab/provision.mjs` with the origins listed at the top of
   `lab/flows.mjs`.
3. Run `lab/flows.mjs` with a disposable database. It starts Core and the Worker
   and drives sign-in, verification, reset, sign-out, adapter revocation and the
   desktop PKCE flows through the real login UI.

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

## Recovering the running provider

These steps have run only on the loopback lab with synthetic accounts, with a
local Core and `psql` in place of the `kemxtri-prod` containers
([result](../reference/f01-06/README.md#latihan-pemulihan-provider)).
`service`, `docker stop` and `docker start` have not run. Rehearse the steps on
the server before relying on them.

A restore returns the provider to the time of the dump. The archive name holds
the time just before it. Users registered since then are gone, changed passwords
revert, and users locked, deactivated or removed since then work again. The
provider loses those events too, so the adapter cannot apply them again. Leave
its cursor alone.

Run in this folder as the deployment user:

```sh
compose() { docker compose -p kemxtri-idp --env-file <env> -f compose.yaml --profile adapter "$@"; }
service() {
  docker ps -aq --filter label=com.docker.compose.project=kemxtri-prod \
    --filter label=com.docker.compose.oneoff=False --filter label=com.docker.compose.service="$1"
}
core_sql() { docker exec -i "$(service postgres)" psql -X -v ON_ERROR_STOP=1 -U kemxtri -d kemxtri; }
```

1. Pass `restore-check.sh` with the archive you are going to restore.
2. Stop Core, so that nobody gets an application session until step 6:
   `docker stop "$(service web)"`.
3. List the provider users Core received a security event for since the dump, and
   keep the output:

   ```sh
   core_sql <<'SQL'
   SELECT u.id AS account, r.subject, min(r.received_at) AS first_event
   FROM accounts.oidc_revocations r
   LEFT JOIN accounts.users u ON u.oidc_issuer = r.issuer AND u.oidc_subject = r.subject
   WHERE r.received_at >= '<dump time, such as 2026-01-31T02:00:00Z>'
   GROUP BY u.id, r.subject ORDER BY 3;
   SQL
   ```

   Then end every Core session:

   ```sh
   core_sql <<'SQL'
   BEGIN;
   DELETE FROM accounts.oidc_handoffs;
   DELETE FROM accounts.oidc_flows;
   DELETE FROM accounts.sessions;
   COMMIT;
   SQL
   ```

4. Remove the provider containers, copy the damaged volumes aside and remove the
   originals. An original is only removed after its copy succeeds.

   ```sh
   compose rm --stop --force
   stamp=$(date -u +%Y%m%dT%H%M%SZ)
   for volume in idp_pgdata idp_bootstrap; do
     copy="kemxtri-idp-damaged-${stamp}_$volume"
     docker volume create "$copy" &&
       docker run --rm --network none -v "kemxtri-idp_$volume:/from:ro" \
         -v "$copy:/to" postgres:17.10-alpine cp -a /from/. /to/ &&
       docker volume rm "kemxtri-idp_$volume" || break
   done
   ```

   Continue only when both originals are gone. Restore into new volumes, one
   command at a time, and stop at the first error:

   ```sh
   umask 077
   work=$(mktemp -d)
   age -d -i <age identity file> -o "$work/archive.tar" <archive>
   tar -C "$work" -xf "$work/archive.tar"
   (cd "$work" && sha256sum -c SHA256SUMS)
   compose up -d --wait idp-postgres
   compose exec -T idp-postgres pg_restore -U postgres -d zitadel --exit-on-error <"$work/zitadel.dump"
   compose create zitadel-api
   compose cp "$work/login-client.pat" zitadel-api:/zitadel/bootstrap/login-client.pat
   compose up -d --wait zitadel-api zitadel-login
   ```

   Delete the `$work` folder, and keep the damaged volumes until the recovery is
   accepted.
5. In the provider console, lock every user from the list in step 3 until you
   know what happened, and require a new password where it had changed. The list
   does not name the event and misses events the adapter had not delivered.
   Repeat other administrator changes made since the dump.
6. Start Core with `docker start "$(service web)"` and the adapter with
   `compose up -d --wait`.

People who registered or activated an account after the dump now have a Core
account linked to a provider user that no longer exists. Registering again is
refused because the address is taken. After checking ownership, use
`unlink-oidc-identity` and `issue-oidc-recovery`
([Core README](../../services/core/api/README.md#upgrading-to-accounts-v2-oidc)).

## Monitoring

| Signal | Alert when |
| --- | --- |
| `https://<idp>/.well-known/openid-configuration` and Core `/api/health`, from outside the host | two failures in a row |
| Container health (provider, login UI, PostgreSQL, adapter) | unhealthy or restarting |
| Adapter health (a complete poll within 5 minutes) | unhealthy |
| Newest backup | older than 26 hours |
| Disk and memory | disk 75% and 85%, available memory under 800 MB |
| Certificate, mail delivery, login token expiry | under 14 days, any failure, under 30 days |

Logs must not contain tokens, codes, reset links or secrets.

## Upgrade

Read the release notes, take and check a backup, change both image tags
together, then `up -d --wait`. Going back requires the backup taken before the
upgrade.
