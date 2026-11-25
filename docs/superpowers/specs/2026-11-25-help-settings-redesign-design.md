# Help and Settings redesign (Design)

> Short design, approved in conversation on 2026-11-25.

## Intent

Help and Settings should look as polished and professional as the
dashboard-01-style pages (Projects, History, Registry). Same content, better
structure; Settings also gathers the app-wide choices.

## Help (`routes/help.tsx`)

- Two columns on wide windows: content left, a sticky **On this page** list
  right (anchors to each section; hidden on narrow windows).
- **From project to print:** a vertical stepper. Each of the 7 steps has a
  numbered circle on a connecting line, an icon, a title and its text.
  Steps with a page of their own link to it (Project → Projects).
- **After printing:** a 2 × 2 grid of tiles with an icon each: New rows
  only, Reprint sheets, Unlock, History & Registry (links to both pages).
- **The printed sheet:** key–value spec list (Sheet size, Per sheet, Layout,
  Security cut, Page label, Colors).
- **Canvas keys:** a shortcut list, action left, keys (`Kbd`) right.
- **Data & backups:** data folder and backup folder with copy buttons, the
  backup and `.kemxtri` notes, the log file, and a button to Settings.
- Copy stays as today (English), reworded only where the new layout needs it.

## Settings (`routes/settings.tsx`)

- Settings-page pattern: a section list on the left (General, Data &
  backups, About; anchors, sticky; a row of links on narrow windows), the
  sections on the right.
- Each section is a bordered card of rows: label and description left,
  control right, rows divided by a line.
- **General:** Language (select: English / Bahasa Indonesia, same store as
  the header globe) and Theme (Light / Dark toggle, same store as the
  header switch; it follows Windows until the other theme is picked).
- **Data & backups:** Data folder and Backup folder (path + copy), Newest
  backup (date · size, or "None yet"), Automatic backups (daily at start-up,
  newest 14 kept), Back up now…, Restore from backup… (existing restore
  confirmation unchanged).
- **About:** version, database schema versions per module, log file path
  (copy).

## Non-goals

- No new settings that change behaviour; no "Open folder" (would need a new
  Tauri plugin); no backend changes.
- Help and Settings copy stays English (only the shell is translated).

## Approaches

- **Restyle with the existing `@workspace/ui` components (picked):** Card,
  Item, Separator, Kbd, Select, ToggleGroup, Button; no new dependencies.
- A docs-style Help with search and accordions: heavier than seven steps
  and a few notes need.

## Left to the builder

- Exact icons; section anchor ids; small spacing details.
- Duplicating Language and Theme in Settings and the header is accepted.
