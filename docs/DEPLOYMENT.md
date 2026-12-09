# Deployment folder checklist

KEMXTRI Studio is a per-user desktop app. It trusts the folders of the
Windows user who runs it, and it cannot tell from source who else can write
to them. This checklist is the deployment-time check for that trust. Run it
once on each production machine, and again after moving the app or its
folders.

## Folders the app writes to

| Folder | What lands there |
| --- | --- |
| `%APPDATA%\KEMXTRI Studio` | Database, `assets\`, `backups\`, `logs\`, single-instance lock |
| Operator-chosen folders | Import sources, project file exports, backup saves, Generate output |

## Check the data folder

In a terminal on the production machine:

```powershell
icacls "$env:APPDATA\KEMXTRI Studio"
icacls "$env:APPDATA\KEMXTRI Studio\assets"
icacls "$env:APPDATA\KEMXTRI Studio\backups"
icacls "$env:APPDATA\KEMXTRI Studio\logs"
```

Pass conditions:

- [ ] Only the operator account, `NT AUTHORITY\SYSTEM`, and
      `BUILTIN\Administrators` hold write (`M`, `F`, or `W`) rights.
- [ ] No other user, group (`Everyone`, `Users`), or same-user sandbox
      identity can create or modify files in these folders.
- [ ] The folder is not a shared, network, removable, or synced location
      (OneDrive, Google Drive, and similar).

If a check fails, remove the broad write entry, for example:

```powershell
icacls "$env:APPDATA\KEMXTRI Studio" /inheritance:r `
  /grant:r "$env:USERNAME:(OI)(CI)F" `
  /grant:r "*S-1-5-18:(OI)(CI)F"
```

Verify the result with `icacls` again before relying on it.

## Check the working folders

- [ ] Import, save, backup, and Generate output folders are local to the
      operator, or are treated as operator-trusted when they are shared or
      synced. Anyone who can write there can also change what the app
      reads back.
- [ ] Generated PDFs and data files stay where the operator expects after
      a Generate; a synced folder is fine for copies, not as the only
      record.
- [ ] No support script or runbook sets `KEMXTRI_DATA_DIR` or `APPDATA`
      for the app. If a runbook must point `KEMXTRI_DATA_DIR` somewhere,
      use a local folder writable only by the operator account. The app
      logs a warning whenever the variable redirects its data folder.

## Decision on record

Per-user profile trust is sufficient for the current deployment shape —
one operator, local folders, no shared data directory — as long as the
checks above pass. Revisit if the app moves to shared machines, shared
folders, or a redirected data directory. Anything already running as the
same Windows user can write the profile folders regardless; keep the
operator account to the people trusted with the wristband data.
