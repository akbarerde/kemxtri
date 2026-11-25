# Help and Settings Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild the Help and Settings pages with a professional layout: sticky section lists, a stepper, icon tiles, spec and shortcut lists, and settings rows (General, Data & backups, About).

**Architecture:** Two shared pieces (`SectionNav`, `PathValue`) plus settings-row primitives; Help content split into `features/help/`; Settings sections in `features/settings/`. Only existing `@workspace/ui` components; theme and language reuse `@/lib/theme` and `@/lib/i18n` stores.

**Tech Stack:** React 19, TanStack Router/Query, Tailwind v4, `@workspace/ui` (base-ui), Tabler icons.

**Spec:** `docs/superpowers/specs/2026-11-25-help-settings-redesign-design.md`

## Global Constraints

- No test files or tooling; verify with `npm run typecheck`, `npm run lint`, `npm run format` in `apps/native/console`.
- No backend changes, no new dependencies.
- Page copy in English; KEMXTRI in caps.
- Stop the user's dev app before editing; restart it after the merge.

## Review Focus

- Narrow window (< lg): section lists don't overlap content; Settings shows its sections as a row of links.
- Backup info still loading or failing → Help shows "…" for paths, never crashes.
- No backup yet → "None yet".
- Language picked in Settings → header globe and sidebar labels follow at once (same store), and vice versa.
- Restore flow unchanged: confirm dialog, safety backup, navigate home.

---

### Task 1: Shared pieces

**Files:**
- Create: `apps/native/console/src/components/section-nav.tsx`
- Create: `apps/native/console/src/components/path-value.tsx`

**Interfaces:**
- Produces: `SectionNav({ title, items }: { title: string; items: ReadonlyArray<{ id: string; label: string }> })` — sticky (`lg:sticky lg:top-6`) list of `<a href="#id">` that scrolls smoothly; `PathValue({ label, path }: { label: string; path: string })` — moved out of `features/settings/data-card.tsx` unchanged.

- [ ] Create both; data-card imports `PathValue` from the new file. Typecheck → clean.

### Task 2: Settings

**Files:**
- Create: `apps/native/console/src/features/settings/settings-section.tsx` — `SettingsSection({ id, title, description?, children })` (heading + bordered card, rows divided) and `SettingRow({ label, description?, children })` (label/description left, control right, stacks on narrow).
- Create: `features/settings/general-section.tsx` — Language `Select` (LANGUAGES, `useLanguage`/`setLanguage`), Theme `ToggleGroup` Light/Dark (`useTheme`/`setTheme`).
- Rename/rework: `features/settings/data-card.tsx` → `data-section.tsx` exporting `DataSection` (rows: Data folder, Backup folder, Newest backup, Automatic backups; Back up now… and Restore from backup… as rows' controls; restore dialog unchanged).
- Create: `features/settings/about-section.tsx` — Version, Database (schema per module `module v<version>`), Log file (`<dataDir>\logs\kemxtri.log` with copy), from `appInfoQuery`.
- Modify: `routes/settings.tsx` — header, then `grid lg:grid-cols-[12rem_minmax(0,1fr)]` with `SectionNav` (title "Settings") and the three sections; max width 5xl.

- [ ] Build, typecheck, lint, format → clean. Commit `feat(console): Settings with General, Data & backups and About sections`.

### Task 3: Help

**Files:**
- Create: `apps/native/console/src/features/help/flow-steps.tsx` — `FlowSteps()`: 7 steps (Project, Wristband, Artwork, Data, Canvas, Preview, Generate) with icon, numbered circle, connecting line; Project links to `/projects`.
- Create: `features/help/help-blocks.tsx` — `AfterPrintingTiles()`, `SheetSpecs()`, `CanvasKeys()`, `DataAndBackups()` (paths via `PathValue`, "…" while loading, button to `/settings`).
- Modify: `routes/help.tsx` — header, then `grid lg:grid-cols-[minmax(0,1fr)_12rem]`: sections left (ids `flow`, `after-printing`, `printed-sheet`, `canvas-keys`, `data`), `SectionNav` (title "On this page") right, hidden below lg.

- [ ] Build, typecheck, lint, format → clean. Commit `feat(console): Help with stepper, tiles and reference lists`.
