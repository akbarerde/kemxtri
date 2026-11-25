# Export History, Code Registry and Help (Design)

> Closes the original spec's app shell. Its NavMain was to hold Dashboard,
> Projects, Code Registry and Export History, and its NavSecondary
> Settings and Help (`2026-11-23-wristband-vdp-design.md`, "App shell",
> call 10). M1 hid the missing pages "until they exist". The user asked to
> make sure nothing from M0–M6 is left ("Pastikan M0 hingga M6 sudah
> selesai semua"). The decisions marked _(call)_ are mine; the user can
> correct them.

## Goals

- **Export History:** every Generate run, so the shop can see what was
  printed, when, and for which wristband.
- **Code Registry:** find any UID issued on this PC, so the shop can tell
  where a code belongs (for example one a gate scanner reports).
- **Help:** the flow and the facts an operator needs, in the app.

## Non-goals

- Editing or deleting runs or codes.
- Exporting the history or the registry to a file.
- Translating page content. Only the nav labels follow the language
  switch, like the rest of the shell.

## Anti-goals

- A page that hides runs or codes of deleted projects. They are history,
  and a retired code must still show that it was used.

## Decisions

### Export History (`/exports`)

- **Columns:** Generated (date and time), Project, Wristband, Print
  ("All rows", "New rows only" or "Reprint"), Rows "a–b", Sheets "PAGE.
  a–b", and the sheet count.
- **Order and paging:** newest first, 10 per page. A filter matches the
  project and wristband names.
- **Links:** the wristband name opens its page.
- **Deleted owners:** a deleted project or wristband shows "Deleted",
  muted _(call)_.
- **Empty state:** "No exports yet. Generate a wristband to see it here."

### Code Registry (`/codes`)

- **Totals:** "{n} active · {m} retired" UIDs.
- **Search:** a search box, case-insensitive, matching any part of a code
  _(call: search first, because the registry can hold hundreds of
  thousands of codes)_.
- **Prompt:** with fewer than 3 characters, the page asks for more.
- **Results:** up to 50.
  - Columns: Code, Status (Active / Retired), Project, Wristband, Row (for
    active codes, the row in the wristband's data), Source and Issued.
  - An exact match comes first.
  - With more than 50: "Showing the first 50. Type more of the code."
- **Deleted owners:** shown as "Deleted".

### Help (`/help`)

- **Content:** one page of short cards:
  - the flow from project to Generate;
  - after printing: "New rows only", "Reprint sheets", Unlock;
  - the print format (sheet, slots, security cut, code limits);
  - canvas keys;
  - data, backups and logs, with this PC's folders.
- **Placement:** in NavSecondary, beside Settings.

### Navigation

- NavMain order: Dashboard, Projects, Export History, Code Registry.
- NavSecondary: Help, then Settings.
- Labels in English and Indonesian:
  - Export History / "Riwayat Ekspor";
  - Code Registry / "Registri Kode";
  - Help / "Bantuan".

## Architecture

- **export module:** `Exports::all_runs()`, newest first.
- **dataset module:** both use only the dataset's own tables.
  - `Datasets::search_codes(query, limit)` returns the matches plus
    whether there were more; each match comes with its row (found in the
    wristband's own rows).
  - `Datasets::code_totals()`.
- **Composition root:** `workflows/history.rs` joins names from the
  projects module.
  - It exposes `export_history` and `search_codes`, plus the totals
    command.
- **Console:**
  - routes `exports.tsx`, `codes.tsx` and `help.tsx`;
  - `features/history`, `features/codes`;
  - sidebar and i18n entries.

## Approaches considered

|          | Option                     | Trade-off                                           | Picked     |
| -------- | -------------------------- | --------------------------------------------------- | ---------- |
| Registry | **Search box**             | Fast with any registry size; matches the lookup use | **Picked** |
|          | Paged list of all codes    | Huge and slow to scan by eye                        |            |
| History  | **One table of all runs**  | Few hundred runs per year; client paging is enough  | **Picked** |
|          | Per-wristband history only | Misses the shop-wide view                           |            |
