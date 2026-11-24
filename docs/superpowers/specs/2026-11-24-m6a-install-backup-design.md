# M6a: Installer, safe startup, backup and restore (Design)

> First part of the original spec's M6 "Polish" (`2026-11-23-wristband-vdp-design.md`).
> Project export/import follows in M6b.

## Intent

KEMXTRI Console has only run as a development build so far. The print shop
needs three things on its one production PC:

- an installed app;
- a clear message when the app cannot start;
- a way to recover its data.

The user asked to continue ("Lanjutkan"), and the remaining milestone is M6
Polish. The decisions marked *(call)* are mine; the user can correct them.

## Goals

- One installer that puts KEMXTRI Console on a Windows PC without admin
  rights, offline when WebView2 is present.
- A startup failure is explained, never silent.
- The data (database and artwork files) is backed up every day, can be
  backed up on demand, and can be restored.

## Non-goals

- Code signing.
- Auto-update.
- Project export/import (M6b).
- Cloud backups.

## Anti-goals

- **Losing or overwriting data without a confirmed restore.** A restore
  always saves the current data first.
- **An older app opening data written by a newer one and changing it.**
- **A backup that restores to something other than what was saved.**

## Decisions

### Installer

- **Format:** NSIS, installed per user (no admin) *(call)*.
- **WebView2:** the bootstrapper is embedded *(call)*. Installing needs no
  internet when WebView2 is already there (always on Windows 11, nearly always
  on Windows 10); otherwise the bootstrapper downloads it. The offline
  installer would add about 130 MB to every installer.
- **Version:** 0.1.0 *(call)*.
- **Shortcut:** in the Start menu.
- **Uninstall:** keeps `%APPDATA%\KEMXTRI` (the NSIS default).

### Safe startup

- **Log file:** errors and panics go to `%APPDATA%\KEMXTRI\logs\kemxtri.log`
  (appended; once over 1 MB it is moved to `kemxtri.old.log`) *(call)*.
- **Startup failure:** a native error dialog reads
  "KEMXTRI Console couldn't start. {reason} Details: {log path}". Then the
  app exits.
- **Data from a newer version:** startup is refused with
  "This data was saved by a newer KEMXTRI Console. Install the latest version."
  instead of migrating or opening it.
- **Data folder override:** `KEMXTRI_DATA_DIR` replaces `%APPDATA%\KEMXTRI`. It
  serves tests and support, and keeps checks away from real data.

### Backups

A backup is a `.zip` containing:

- `kemxtri.db`, a consistent SQLite online-backup snapshot;
- `assets\…`, the artwork files;
- `backup.json` with:
  - `app`: "KEMXTRI Console";
  - `version`;
  - `createdAtMs`;
  - `schema`: module → version.

**Automatic backups:**

- **When:** at startup, once per calendar day, in the background *(call)*.
- **Where:** `%APPDATA%\KEMXTRI\backups\KEMXTRI backup YYYY-MM-DD.zip`.
- **How many:** the 14 newest are kept *(call)*.

**Manual backup:** "Back up now…" on a Settings page saves the `.zip`
wherever the user chooses.

**Restore:** "Restore from backup…" on the Settings page.

- **Checks before restoring.** The file must have `backup.json` and a readable
  database whose schema is not newer than the app's. Otherwise:
  - "This file is not a KEMXTRI backup.";
  - "This backup is from a newer KEMXTRI Console.".
- **Confirmation.** The user confirms the message "This replaces all projects,
  wristbands, data, canvases and artwork with the backup from {date}. The
  current data is backed up first."
- **Order of work.** The backup's database is migrated up to this version
  outside the live one, and its missing artwork files are added (existing ones
  are kept). Then, under one database lock, the current data is saved as a
  "before restore" backup and the backup's pages are copied into the open
  database. A restore waits for Generate to finish. The UI reloads all its
  data.

### Settings page

- Opened from the sidebar ("Settings"; in Bahasa Indonesia "Pengaturan").
- A "Data" card shows:
  - the data folder;
  - the backup folder;
  - the date of the newest backup;
  - the backup and restore actions.

## Approaches considered

| | Option | Trade-off | Picked |
|---|---|---|---|
| Backup format | **ZIP of an online-backup DB snapshot + assets + manifest** | One file, consistent snapshot while running | **Picked** |
| | Copy the DB file | Can catch a half-written WAL state | |
| Restore | **Swap the open connection in place** | No restart; one mutex | **Picked** |
| | Write files, ask to restart | Simpler, but the user must restart | |
| Installer | **NSIS per user** | No admin; Tauri's default on Windows | **Picked** |
| | MSI | Needs admin and WiX | |

## Left to the builder

- The zip crate's version.
- The exact Settings layout within `docs/DESIGN.md`.
