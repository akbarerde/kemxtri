# M6a Installer, Safe Startup, Backup and Restore Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** KEMXTRI Console installs from one NSIS installer, explains any startup failure, refuses data from a newer version, backs its data up daily and on demand, and restores a backup.

**Architecture:**
- **Composition root only.** No module changes: backup spans every module's tables (one SQLite file) plus the artwork assets.
  - `startup.rs`: data folder, log file, error dialog.
  - `db.rs`: newer-schema guard.
  - `workflows/backup.rs`: zip writing, validation, and restore by swapping the connection under the DB mutex.
- **UI:** a Settings page with the backup actions.
- **Installer:** the Tauri bundler.

**Tech Stack:** Rust (rusqlite `backup` feature, `zip`), Tauri 2 bundler (NSIS), tauri-plugin-dialog, React.

**Spec:** `docs/superpowers/specs/2026-11-24-m6a-install-backup-design.md`

## Global Constraints

### Rules carried over

- No test files or tooling. Verify with scratch crates and scripts plus CDP checks.
- Never touch "KEMXTRI Fest 2026". From Task 1 on, CDP checks run with `KEMXTRI_DATA_DIR` set to a scratch folder, never the real data.
- UI copy and docs are in English; "KEMXTRI" in caps. Nav labels also in Bahasa Indonesia through `lib/i18n`.
- Gate after each task:
  - `pnpm format`;
  - `pnpm turbo run typecheck lint build --force`;
  - `pnpm rust:lint`.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; never push.

### Paths, names and limits

- **Data folder:** `KEMXTRI_DATA_DIR` if set, else `%APPDATA%\KEMXTRI`.
- **Log:** `logs\kemxtri.log`. Once over 1 MB it is renamed to `kemxtri.old.log` before writing.
- **Backups:**
  - folder: `backups\`;
  - automatic: `KEMXTRI backup YYYY-MM-DD.zip` (local date), once a day at startup, the 14 newest kept;
  - manual default name: `KEMXTRI backup YYYY-MM-DD HHmm.zip`.
- **Zip entries:**
  - `backup.json`: `{ app: "KEMXTRI Console", version, createdAtMs, schema: { module: version } }`;
  - `kemxtri.db`;
  - `assets/<file>`.

### Messages (exact)

**Startup:**
- Dialog title: "KEMXTRI Console"
- Dialog body: "KEMXTRI Console couldn't start. {reason}\n\nDetails: {log path}"
- Newer data: "This data was saved by a newer KEMXTRI Console. Install the latest version."

**Backup and restore:**
- "This file is not a KEMXTRI backup."
- "This backup is from a newer KEMXTRI Console."
- "Restore the backup from {date}?" with body "This replaces all projects, wristbands, data, canvases and artwork with the backup. The current data is backed up first."
- Toasts: "Backup saved" and "Backup restored".

**Installer:** NSIS, `installMode: currentUser`, WebView2 `embedBootstrapper`, version 0.1.0.

## Review Focus

1. **A restore while another command holds the DB.** It waits for the mutex and never leaves a half-swapped connection; a failure keeps the current data.
2. **A backup file that isn't a zip, or a zip without `backup.json`.** It is refused with the message, and nothing changes.
3. **An automatic backup on a day with no data folder yet** (first run). Nothing breaks, and the first backup is made on the next start.
4. **A restore of an older backup.** Its schema is migrated up and the app works afterwards.
5. **A missing artwork file referenced by the DB when backing up.** The backup still succeeds, and the missing file is listed in the log.

---

### Task 1: Safe startup

**Files:**

- `src-tauri/src/{startup.rs (new),lib.rs,db.rs}`;
- the composition root `Cargo.toml`, adding the `backup` feature for rusqlite in the workspace.

**Interfaces — Produces:**

- `startup::data_dir(default: PathBuf) -> PathBuf`, which honours `KEMXTRI_DATA_DIR`.
- `startup::log(dir: &Path, line: &str)`: timestamped, with rotation.
- `startup::install_panic_log(dir)`.
- `startup::fail(app_handle_or_none, reason, log_path) -> !`: a blocking dialog, then exit 1.
- `db::DbError::NewerData` (the newer-data message), returned by `migrate` before any step runs when the DB has a module version above the app's highest step for that module.

- [ ] **Step 1: Scratch `m6t1` first.** It includes `src/db.rs` via `#[path]`. Checks:
  1. A fresh DB migrates.
  2. A DB with `schema_migrations` (dataset, 99) → `NewerData`, and no step is applied.
  3. A module with no rows applies all its steps.
  4. Log rotation: 1.1 MB → `.old.log` plus a new file.
- [ ] **Step 2: Implement.**
  - `setup()` failures and an open/migrate error call `fail`.
  - A panic hook logs the panic.
  - On a successful start, log "Started {version}; data in {dir}".
- [ ] **Step 3: Run** `m6t1` → `ALL CHECKS PASSED`. Start the debug app with `KEMXTRI_DATA_DIR` = a scratch folder whose DB has dataset v99. The log gets the newer-data line and the process waits on the dialog; then kill it (no screen capture).
- [ ] **Step 4: Commit** `feat(console): log, startup error dialog and newer-data guard`.

### Task 2: Backup and restore

**Files:** `src-tauri/src/{workflows/backup.rs (new),commands/backup.rs (new),lib.rs,ipc.rs,state.rs}`, `Cargo.toml` (+ `zip`).

**Interfaces — Produces:**

- `BackupInfoDto { dataDir, backupDir, latest: Option<{ path, createdAtMs, sizeBytes }>, automaticCount }`.
- Commands:
  - `backup_info()`;
  - `backup_now(path) -> BackupFileDto { path, createdAtMs, sizeBytes }`;
  - `inspect_backup(path) -> { createdAtMs, version }`, which validates;
  - `restore_backup(path) -> ()`.
- `backup::daily(state)` is called from `setup` in a background thread.
- `AppState` keeps its fields; restore swaps the connection inside `db: Mutex<Connection>`.

- [ ] **Step 1: Implement.**
  - **Snapshot:** `rusqlite::backup::Backup` into a temp file, then zip it. Missing assets are logged and skipped.
  - **Restore:**
    - validate;
    - `backup_now` into `backups\KEMXTRI backup before restore YYYY-MM-DD HHmm.zip`;
    - extract into a temp folder;
    - lock the DB, open the new file, migrate it, then copy it over `kemxtri.db` via the backup API (dest = the current connection), so the live connection stays valid;
    - copy the assets (missing ones only).
- [ ] **Step 2: CDP checks over IPC** (app started with `KEMXTRI_DATA_DIR` = scratch). Checks:
  1. The first start makes today's automatic backup.
  2. 16 older dated files → restart keeps the newest 14.
  3. backup_now → the zip has `backup.json` with the schema, plus the db and assets.
  4. Create a project → back up → delete it → restore → the project and its artwork are back, and a "before restore" backup exists.
  5. A non-zip, and a zip without `backup.json` → "This file is not a KEMXTRI backup."
  6. A `backup.json` with schema dataset 99 → "This backup is from a newer KEMXTRI Console."
  7. Restoring a backup from before the merge/export modules (built by removing their tables) migrates up.
- [ ] **Step 3: Commit** `feat(console): automatic and manual backups, restore`.

### Task 3: Settings page

**Files:**

- `src/routes/settings.tsx` (new);
- `src/features/settings/{data-card.tsx,queries.ts}` (new);
- `src/components/app-sidebar.tsx`;
- `src/lib/i18n/*` (nav.settings: "Settings" / "Pengaturan");
- `src/lib/ipc/files.ts` (`pickBackupSavePath`, `pickBackupFile`).

- [ ] **Step 1: Implement** the Data card:
  - the data folder and backup folder (monospace, copyable);
  - "Newest backup: {date} ({size})";
  - "Back up now…";
  - "Restore from backup…", which validates and then confirms.
  - After a restore, run `queryClient.invalidateQueries()` and go to `/`.
- [ ] **Step 2: CDP checks** with the scratch data folder (pickers stubbed):
  1. The nav item works in EN and ID.
  2. The card shows the folders and the newest backup.
  3. Back up now → toast; the newest backup updates.
  4. Restore an earlier backup → confirm → data back, landing on `/`.
  5. An invalid file shows the message.
  6. Screenshot.
- [ ] **Step 3: Commit** `feat(console): settings page with backup and restore`.

### Task 4: Installer

**Files:** `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` (version), `package.json` (version), README (install section).

- [ ] **Step 1: Configure.**
  - Set `bundle.active` to true with `targets: ["nsis"]`.
  - Set `windows.nsis.installMode: "currentUser"` and `webviewInstallMode.type: "embedBootstrapper"`.
  - Set the version to 0.1.0.
- [ ] **Step 2: Run** `pnpm tauri build` and check:
  - `KEMXTRI Console_0.1.0_x64-setup.exe` exists;
  - the release exe started with `KEMXTRI_DATA_DIR` = scratch logs "Started 0.1.0" and makes its first automatic backup.
  - The installer is not run on this PC (it would change the user's system).
- [ ] **Step 3: Commit** `build: NSIS installer for KEMXTRI Console 0.1.0`.

### Task 5: Acceptance and merge

- [ ] Update the README: installing, the data folder, backups and logs.
- [ ] Run the full gate, then the final review.
- [ ] Delete the scratch data folders.
- [ ] Fast-forward `master` and delete the branch.
- [ ] Restart the dev app normally.
- [ ] Update memory.
