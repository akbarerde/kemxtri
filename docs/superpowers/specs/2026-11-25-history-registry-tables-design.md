# History and Registry tables like dashboard-01 (Design)

> Short design, approved in conversation on 2026-11-25.

## Intent

The History (`/exports`) and Registry (`/codes`) tables should look and
behave like the shadcn/ui dashboard-01 data table, as the Projects and
Wristbands tables already do.

## Goals

- **History** (`features/history/export-history-table.tsx`):
  - View tabs on the left: All / All rows / New rows only / Reprint, each
    with its count (`DataTableViews`). The name filter moves to the right,
    beside Customize Columns.
  - A checkbox column (`selectColumn`); the summary becomes
    "X of N row(s) selected." (the default `DataTablePagination` summary).
  - The Print badge gets an icon per scope: All rows, New rows only,
    Reprint.
  - A ⋮ menu per row: Open wristband, Open data. Disabled when the project
    or wristband was deleted.
- **Registry** (`features/codes/code-search.tsx`):
  - The matches move onto the shared `DataTable` + `DataTablePagination`
    + `DataTableColumnsMenu` (sticky muted header, pages, hideable
    columns). The search box stays on top, as the page's main control.
  - View tabs on the left: All / Active / Retired, with counts of the
    current matches.
  - A checkbox column; with rows selected, a **Copy codes** button copies
    the selected codes (one per line).
  - The Status badge gets an icon: Active a green filled check, Retired a
    muted icon (the retired date stays in its title).
  - A ⋮ menu per row: Copy code, Open data (disabled when deleted).
  - "Showing the first N. Type more of the code." stays when the search
    is capped.

## Non-goals

- No drag handles on either table: History is always newest first and
  Registry is a search result, so there is no order to set by hand.
- No backend changes.

## Approaches

- **Reuse the shared data-table components (picked).** Both tables use
  the same `DataTable`, toolbar, views, select column and row actions as
  Projects and Wristbands, so all tables match.
- Hand-style the Registry's plain `<Table>` to look alike: less code
  moved, but the tables would drift apart again.

## Left to the builder

- Exact Tabler icons, as long as they read clearly at badge size.
- Selection resets when the view, filter or search changes.
- Copy uses `navigator.clipboard` with a success / error toast, like the
  Data tab's Copy row.
