# Go-live runbook: from the one-PC app to the hub

Use this runbook to move the one-PC app's data to the VPS during the agreed maintenance window.

Replace the placeholders first and keep this list at hand:

| Placeholder | Meaning |
| --- | --- |
| `<VPS_HOST>` | The VPS hostname or IPv4 address |
| `<DOMAIN>` | The marketplace domain, for example `example.com` |
| `<ORGANIZER_DOMAIN>` | The organizer / Console server domain, for example `organizer.example.com`. **Console and Studio talk to this one.** |
| `<RESEND_API_KEY>` | The Resend API key |
| `<MAIL_FROM>` | A sender address on a domain verified in Resend |
| `<OWNER_EMAIL>` | The email of the first Owner (you) |
| `<OWNER_NAME>` | Their display name |
| `<DATE>` | Today as `YYYY-MM-DD` |
| `<REVIEWED_STAGE_6_COMMIT>` | The reviewed commit to deploy |
| `<POSTGRES_PASSWORD>`, `<POSTGRES_SERVER_PASSWORD>` | Two different URL-safe passwords you make up now |

**Before you start**

- Tell the user, in Indonesian, before the real run: _"Setelah go-live, aplikasi lama tidak boleh dipakai untuk menulis lagi. Semua perubahan setelah titik ini akan hilang."_ Ask for the go-live time and wait for the yes.
- Close the old KEMXTRI app and any KEMXTRI development instance using `%APPDATA%\KEMXTRI`.
- Agree on the reviewed Stage 6 commit for the deployment. The coordinating thread handles branch integration.

## 1. Copy the real data (read-only)

The old app's database is only read through SQLite's backup API, never opened by the import itself. The artwork folder is copied beside it. Both go to `%APPDATA%\KEMXTRI-hub-backup`, a sibling folder the import accepts.

```powershell
$stamp = "<DATE>"
$backup = Join-Path $env:APPDATA "KEMXTRI-hub-backup\go-live-$stamp"
if (Test-Path -LiteralPath $backup) { throw 'Choose a new backup destination before continuing.' }
New-Item -ItemType Directory $backup -ErrorAction Stop | Out-Null
python -I -c "import sqlite3,sys; from pathlib import Path; s=sqlite3.connect(Path(sys.argv[1]).as_uri()+'?mode=ro',uri=True); d=sqlite3.connect(sys.argv[2]); s.backup(d); assert d.execute('PRAGMA quick_check').fetchall()==[('ok',)]; d.close(); s.close()" "$env:APPDATA\KEMXTRI\kemxtri.db" "$backup\kemxtri-before-hub-$stamp.db"
if ($LASTEXITCODE -ne 0) { throw 'SQLite backup or integrity check failed.' }
robocopy "$env:APPDATA\KEMXTRI\assets" "$backup\assets-$stamp" /E /R:1 /W:1
if ($LASTEXITCODE -gt 7) { throw 'Artwork copy failed.' }
```

## 2. Provision and deploy the server

1. Create the VPS (Ubuntu 24.04, 4 GB RAM or more recommended; a smaller one gets a 2 GB swap file from `setup-vps.sh`). Point the **A records** for `<DOMAIN>`, `<ORGANIZER_DOMAIN>`, `<AUTH_DOMAIN>` and `<TEAM_DOMAIN>` at its IPv4 address and check each with `nslookup`.
2. Copy `setup-vps.sh` and your SSH public key to the VPS and run it as root (see [README.md](PRODUCTION-DEPLOYMENT.md) for the details): `bash setup-vps.sh /path/to/dev-pc-key.pub`. Check you can log in as `kemxtri` with that key, then close the root session.
3. As `kemxtri` on the VPS create `/opt/kemxtri/.env` from [.env.example](../../infra/deployment/prod/.env.example) (`chmod 600`):
   - `MARKETPLACE_DOMAIN=<DOMAIN>`, `ORGANIZER_DOMAIN=<ORGANIZER_DOMAIN>`
   - `AUTH_DOMAIN=<AUTH_DOMAIN>`, `TEAM_DOMAIN=<TEAM_DOMAIN>`
   - `MARKETPLACE_ORIGIN=https://<DOMAIN>`, `ORGANIZER_ORIGIN=https://<ORGANIZER_DOMAIN>`
   - `POSTGRES_PASSWORD=<POSTGRES_PASSWORD>`, `POSTGRES_SERVER_PASSWORD=<POSTGRES_SERVER_PASSWORD>`
   - `DATABASE_URL=postgresql://kemxtri_server:${POSTGRES_SERVER_PASSWORD}@postgres:5432/kemxtri`
   - `RESEND_API_KEY=<RESEND_API_KEY>`, `MAIL_FROM=<MAIL_FROM>`
4. On this PC create `infra/deployment/prod/.env.deploy` with `DEPLOY_HOST=<VPS_HOST>` and the same four `*_DOMAIN` settings. Run `ssh kemxtri@<VPS_HOST>` once to verify the host key.
5. Deploy from a clean checkout of the reviewed release commit:

   ```powershell
   git switch --detach <REVIEWED_RELEASE_COMMIT>
   if ($LASTEXITCODE -ne 0) { throw 'Could not check out the reviewed commit.' }
   if (git status --porcelain) { throw 'Use a clean checkout.' }
   pnpm install --frozen-lockfile
   if ($LASTEXITCODE -ne 0) { throw 'Dependency install failed.' }
   pnpm prod:deploy
   if ($LASTEXITCODE -ne 0) { throw 'Deploy failed.' }
   ```

   It lists the verified commit and all four hosts. If deployment fails during the transition, `/opt/kemxtri/deploy.pending` lists the attempted checkout and its Compose configuration hash. Use the corresponding file under `deploy/layouts` to inspect logs.
6. From the PC, check the four HTTPS sites, then open the VPS shell:

   ```powershell
   curl.exe --fail https://<DOMAIN>/api/health
   curl.exe --fail https://<ORGANIZER_DOMAIN>/api/health
   curl.exe --fail https://<AUTH_DOMAIN>/api/health
   curl.exe --fail https://<TEAM_DOMAIN>/api/health
   ssh kemxtri@<VPS_HOST>
   ```

7. In the VPS shell, check `pg_dump`, create the first Owner, and stop Core API and Worker until the bundles are in place. Save the generated password in a password manager.

   ```sh
   set -eu
   cd /opt/kemxtri
   active=$(sed -n '1p' deploy.verified)
   test -f "$active/infra/deployment/prod/compose.yaml"
   layout="deploy/layouts/$(sed -n '3p' deploy.verified).json"
   test -f "$layout"
   hub() { docker compose -p kemxtri-prod --env-file /dev/null -f "$layout" "$@"; }
   hub exec web sh -ec 'pg_dump -Fc "$DATABASE_URL" -f /tmp/check.dump; ls -l /tmp/check.dump; rm /tmp/check.dump' &&
   hub exec web kemxtri-api create-owner --email '<OWNER_EMAIL>' --name '<OWNER_NAME>' &&
   hub stop web worker
   ```

   Check all three commands succeeded, then leave the VPS shell with `exit`.

## 3. Import the real data into the VPS database

The import runs on this PC, writes to the VPS PostgreSQL through an SSH tunnel (PostgreSQL has no public port), and writes the project bundles to a local folder that is copied to the VPS afterwards.

1. Build the server tool once: `cargo build --release -p kemxtri-api`.
2. Open the tunnel in its own terminal and leave it open. PostgreSQL's container address on the VPS is looked up first:

   ```powershell
   $pg = ssh kemxtri@<VPS_HOST> "docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' kemxtri-prod-postgres-1"
   ssh -N -o ExitOnForwardFailure=yes -L "127.0.0.1:15432:${pg}:5432" kemxtri@<VPS_HOST>
   ```

3. In another terminal run the import. It builds each project's bundle from the artwork and seeds this PC's new Studio store into `C:\kemxtri-studio-seed`. Use new paths for both output folders.

   ```powershell
   $stamp = "<DATE>"
   $backup = Join-Path $env:APPDATA "KEMXTRI-hub-backup\go-live-$stamp"
   $env:DATABASE_URL = "postgresql://kemxtri_server:<POSTGRES_SERVER_PASSWORD>@127.0.0.1:15432/kemxtri"
   $env:DATA_DIR = "C:\kemxtri-import-data"
   $env:KEMXTRI_MANAGED_MIGRATIONS = 'true'
   .\target\release\kemxtri-api.exe import `
     --sqlite "$backup\kemxtri-before-hub-$stamp.db" `
     --assets "$backup\assets-$stamp" `
     --seed-studio "C:\kemxtri-studio-seed"
   if ($LASTEXITCODE -ne 0) { throw 'Import failed. Check the report before continuing.' }
   ```

   - It stops with a message, changing nothing, if an artwork file is missing, a row cannot be copied, or **any** figure differs. The report is written next to the copy: `import-report-<DATE>.txt` and `.json`. Read the `Differences` and `Skipped on purpose` parts.
   - Success looks like `Verification: N lines compared, 0 differences`. Keep the report.
   - After a failed import transaction, correct the reported issue and rerun the import. If the command reports `Import committed` and gives a temporary Studio store path, move that completed store to the requested seed folder and continue with step 4. An interrupted bundle upload can also resume at step 4.
4. Copy the bundle files to the VPS and check them (still on this PC):

   ```powershell
   ssh kemxtri@<VPS_HOST> 'mkdir -p /opt/kemxtri/deploy/import-bundles'
   if ($LASTEXITCODE -ne 0) { throw 'Could not prepare the bundle upload folder.' }
   Get-ChildItem -LiteralPath C:\kemxtri-import-data\files\bundles -Filter *.kemxtri -File | ForEach-Object {
     scp $_.FullName kemxtri@<VPS_HOST>:/opt/kemxtri/deploy/import-bundles/
     if ($LASTEXITCODE -ne 0) { throw "Bundle upload failed for $($_.Name)." }
   }
   ssh kemxtri@<VPS_HOST>
   ```

   In the VPS shell, copy the bundles when the import created any. Run `verify-files` in either case and start Core API and Worker after it succeeds.

   ```sh
   set -eu
   cd /opt/kemxtri
   active=$(sed -n '1p' deploy.verified)
   test -f "$active/infra/deployment/prod/compose.yaml"
   layout="deploy/layouts/$(sed -n '3p' deploy.verified).json"
   test -f "$layout"
   hub() { docker compose -p kemxtri-prod --env-file /dev/null -f "$layout" "$@"; }
   hub run --rm --no-deps --user root --entrypoint mkdir web -p /data/files/bundles &&
   hub cp /opt/kemxtri/deploy/import-bundles/. web:/data/files/bundles/ &&
   hub run --rm --no-deps --user root --entrypoint chown web -R 1000:1000 /data/files &&
   hub run --rm --no-deps web verify-files &&
   hub up -d --wait web worker
   ```

   `verify-files` must print `Bundles: N, damaged or missing: 0`. If the import reported zero bundles, skip `scp` and the first three `hub` commands.
5. Close the tunnel (Ctrl+C in its terminal). Delete `C:\kemxtri-import-data` once the VPS check passed.

## 4. Install the apps on this PC

1. Build both installers against the real server (the address is baked in as the default and can still be changed in the sign-in screen):

   ```powershell
   $env:KEMXTRI_SERVER_URL = "https://<ORGANIZER_DOMAIN>"
   pnpm console:build
   pnpm studio:build
   ```

   The installers are `target\release\bundle\nsis\KEMXTRI Console_0.1.0_x64-setup.exe` and `KEMXTRI Studio_0.1.0_x64-setup.exe`.
2. With Studio closed, place the seeded store before running the installer. If `%APPDATA%\KEMXTRI Studio` already contains data, stop and resolve which store to keep before proceeding.

   ```powershell
   $studio = Join-Path $env:APPDATA 'KEMXTRI Studio'
   if (Test-Path -LiteralPath $studio) {
     if (Get-ChildItem -LiteralPath $studio -Force) { throw 'The Studio store already contains data.' }
     Remove-Item -LiteralPath $studio -ErrorAction Stop
   }
   Move-Item -LiteralPath C:\kemxtri-studio-seed -Destination $studio -ErrorAction Stop
   ```

3. Install Console and Studio using the generated installers.
4. Sign in to both as `<OWNER_EMAIL>` with the password from `create-owner`. Spot-check three invoices and the balance sheet in Console, and three checked-in projects in Studio.
5. Settings → Backups → **Pull now** in Console. The first night's backup runs at 02:00 Asia/Jakarta; pull again the next morning and see the date.

## 5. After go-live

- The old app (`%APPDATA%\KEMXTRI`) stays as it is, read-only in spirit: do not write to it any more. Keep the backup copy folder.
- Restart the dev app setup on a **local scratch server and scratch data**, never on the real data (`KEMXTRI_DATA_DIR` set to a scratch folder).
- Invite staff in Console → Settings → Users.
- Restore procedure: [README.md](PRODUCTION-DEPLOYMENT.md#restore).
