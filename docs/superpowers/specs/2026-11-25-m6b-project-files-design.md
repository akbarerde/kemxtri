# M6b: Project export and import (Design)

> Second part of the original spec's M6 "Polish"
> (`2026-11-23-wristband-vdp-design.md`). M6a delivered the installer and
> whole-data backups.

## Intent

A backup holds all data at once. A print shop also needs to move one
project at a time:

- **Archive.** Export a finished project, delete it from the app, and
  import it a year later to reprint it with the same codes.
- **Move.** Carry a project to another PC that runs KEMXTRI Console.

The user asked to continue ("Lanjut"). The decisions marked *(call)* are mine;
the user can correct them.

## Goals

- Export one project to one file: its wristbands, artwork, data, canvases,
  lock state and export history.
- Importing that file gives back the same project. Its codes, rows, canvases
  and "New rows only" state are unchanged, so a reprint is identical.

## Non-goals

- Merging two edited copies of a project.
- Importing a project as a copy with new codes.
- Exporting several projects in one file.

## Anti-goals

- **Two projects on one PC printing the same codes because of an import.**
- **An import that changes or loses data in other projects.**
- **An import that leaves half a project behind when it fails.**

## Decisions

### File

A `.kemxtri` file is a zip *(call)* holding:

- `project.json`, with:
  - `app`: "KEMXTRI Console";
  - `version`;
  - `createdAtMs`;
  - `schema` (module → version);
  - `project` (`id`, `name`);
  - `wristbands` (count).
- `project.db`: a SQLite file with the current schema. It holds only this
  project's rows from every module table.
- `assets/<sha256>.<ext>`: the project's artwork files.

The default file name is `<project name>.kemxtri`.

### Import

**Identity.** An import keeps the project's and wristbands' IDs *(call)*.
The same file always means the same project, and its codes stay its own.

**Project already on this PC** (same ID). The user confirms
"Replace {name}?": "The project on this PC is replaced with the one in the
file, including its wristbands, data, canvases and export history."
Otherwise nothing is imported *(call)*. A copy would print the same codes
twice, so the import never makes one.

**Remains of a deleted project** (retired codes, export history under the
same wristband IDs). The import replaces them silently: the archived
project is coming back.

**Codes already used by another project on this PC.** The import still
goes ahead, and the user is warned: "{n} codes in this project are also
used by another project on this PC." This follows the original spec:
duplicates across projects warn, they don't block.

**Refused files.** Nothing changes, and one of these messages is shown:

- "This file is not a KEMXTRI project." (not a zip, no manifest, wrong app,
  no or unreadable database, or not exactly one project);
- "This project is from a newer KEMXTRI Console."

**Older files.** A file from an older version is migrated up first.

**Code registry.** The registry of issued codes is merged, never replaced.
Codes this PC issued after the file was made stay registered (retired), so
they are never issued again.

**Atomicity.** The rows go in within one transaction. The artwork files
are added before it, and existing files are kept.

### UI

- **Project page:** "Export…" next to Edit. A save dialog opens, then the
  toast "Project exported".
- **Projects page:** "Import…" next to New Project:
  - an open dialog (`.kemxtri`);
  - the file is checked;
  - if the project is already here, a confirmation;
  - the toast "Project imported", plus the warning above when it applies;
  - then the project opens.

## Architecture

- **Table lists.** Each module lists the tables that hold per-project rows,
  each with its key column. The key is a project ID or a wristband ID.
  The list is published as `portable_tables()`, using a small kernel type.
- **Copying rows.** The composition root moves rows table by table with
  `ATTACH` and explicit column lists. It never reads a module's columns
  itself. The one exception is the generic `PRAGMA table_info` used to build
  the column lists.
- **Code check.** The dataset module answers the warning above with
  `codes_issued_elsewhere`.

## Approaches considered

| | Option | Trade-off | Picked |
|---|---|---|---|
| Format | **Zip with a SQLite subset + assets** | Same schema and migrations as the app; exact rows | **Picked** |
| | JSON per module | Each module writes serializers; easy to drift | |
| Row copy | **Generic copy driven by module table lists** | One small list per module; no per-table code | **Picked** |
| | Module facades export and import their own rows | Most encapsulated, but five times the code | |
| Existing project | **Replace after confirm** | Reprints stay identical; no duplicate codes | **Picked** |
| | Import as a copy | Duplicate codes on one PC | |

## Left to the builder

- The exact placement of the buttons within `docs/DESIGN.md`.
