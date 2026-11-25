# History and Registry Tables Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the History and Registry tables the dashboard-01 data-table look: view tabs, checkboxes, icon badges, row menus, and (Registry) the shared table, columns menu and pages.

**Architecture:** Both tables reuse the shared pieces in `apps/native/console/src/components/data-table/` (`DataTable`, `DataTablePagination`, `DataTableToolbar`, `DataTableViews`, `DataTableColumnsMenu`, `selectColumn`, `RowActions`) exactly as `features/projects/wristbands-table.tsx` does. Views filter the rows before they reach `useTable`. No backend changes.

**Tech Stack:** React 19, TanStack Table v9 alpha (`useTable`, `createColumnHelper<DataTableFeatures, T>`), TanStack Router `Link`, Tabler icons, `@workspace/ui` (base-ui) components, sonner toasts.

**Spec:** `docs/superpowers/specs/2026-11-25-history-registry-tables-design.md`

## Global Constraints

- No test files or test tooling in the repo; verify with `npm run typecheck`, `npm run lint`, `npm run format` in `apps/native/console`.
- English UI copy; KEMXTRI in caps.
- No drag handles; no backend changes.
- Item menus that open a deleted project or wristband are disabled.

## Review Focus

- A view tab whose count is 0 → the tab still shows (no badge), selecting it shows the empty message, not a crash.
- Changing view, filter or search while rows are selected → selection clears, so "Copy codes" never copies hidden rows.
- Changing view while on page 3 → back to page 1 (no empty page past the end).
- Run or code whose project or wristband was deleted → names show "Deleted", menu items disabled, no broken links.
- Registry capped search (`more: true`) → "Showing the first N. Type more of the code." still shows under the table.

---

### Task 1: History table

**Files:**
- Modify: `apps/native/console/src/features/history/export-history-table.tsx`

**Interfaces:**
- Consumes: `DataTableViews<TValue>({ views, value, onValueChange })`, `selectColumn<T>()`, `RowActions({ label, children })` from `@/components/data-table/data-table-toolbar`.

- [ ] **Step 1:** Add `type View = "all" | ScopeDto` and views All / All rows / New rows only / Reprint with counts from `rows` (after the name filter). Filter `visible` by view.
- [ ] **Step 2:** Toolbar: `DataTableViews` on the left; filter input + `DataTableColumnsMenu` on the right in one `flex items-center gap-2` group.
- [ ] **Step 3:** Columns: `selectColumn<HistoryRunDto>()` first; Print badge gets `SCOPE_ICON: Record<ScopeDto, ReactNode>` (all `IconStack2`, newRows `IconRowInsertBottom`, reprint `IconRefresh`); add an `actions` display column with `RowActions` → "Open wristband" (`/projects/$projectId/wristbands/$wristbandId`) and "Open data" (`…/data`), both `disabled` when `projectName` or `wristbandName` is null.
- [ ] **Step 4:** Drop the custom `summary` so pagination shows "X of N row(s) selected.". Reset `rowSelection` and `pageIndex` when view or filter changes (`table.resetRowSelection()`, `table.setPageIndex(0)` in the change handlers).
- [ ] **Step 5:** Run typecheck, lint, format → all clean. Commit `feat(console): History table with views, selection and row menu`.

### Task 2: Registry table

**Files:**
- Modify: `apps/native/console/src/features/codes/code-search.tsx`

**Interfaces:**
- Consumes: as Task 1, plus `DataTable({ table, emptyMessage })`, `DataTablePagination({ table })`, `dataTableFeatures`.

- [ ] **Step 1:** Build columns with `createColumnHelper<DataTableFeatures, CodeMatchDto>()`: select, Code (mono, not hideable), Status (badge: active `IconCircleCheckFilled` with `fill-green-500 dark:fill-green-400`, retired `IconCircleX` muted, retired title kept), Project, Wristband (links / "Deleted"), Row (right, tabular), Source, Issued, actions (`RowActions`: "Copy code", "Open data" disabled when deleted). Row id: `${code}-${wristbandId}`.
- [ ] **Step 2:** Views All / Active / Retired with counts of `search.data.matches`; filter by view; reset selection and page on view or query change.
- [ ] **Step 3:** Layout: search box on top (unchanged), then `@container/data-table` block with `DataTableToolbar` (views left; right: "Copy codes" button shown when selection > 0, `DataTableColumnsMenu`), `DataTable`, `DataTablePagination`, then the capped-search note. Keep the short / error / no-match messages as they are. Copy codes writes selected codes joined by `\n`, toast "Codes copied" / "Couldn't copy the codes.".
- [ ] **Step 4:** Run typecheck, lint, format → clean. Commit `feat(console): Registry results on the shared data table`.
