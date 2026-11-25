# Full UI Translation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every screen of KEMXTRI Console follows the language chosen in Settings (English or Bahasa Indonesia), with one consistent glossary.

**Architecture:** Dictionaries are split by area under `lib/i18n/{en,id}/`. `en` is the key source and `id` is type-checked against it. `useT()` returns a translator that stays the same for each language, with params, plurals, rich text and locale formatters. Backend error messages are translated in the UI by matching them against their English templates.

**Tech Stack:** React 19, TanStack Router/Query/Table, TypeScript, `Intl` (PluralRules, NumberFormat, DateTimeFormat).

**Spec:** `docs/superpowers/specs/2026-11-26-full-translation-design.md`

## Global Constraints

- Project rule: no test files in the repo. Checks are `npm run typecheck`, `npm run lint`, `npm run format` (in `apps/native/console`), plus scratch scripts run with `tsx` outside the repo.
- English copy stays exactly as it is today, unless a string is moved into the dictionary unchanged.
- Indonesian follows the spec's glossary and voice. KEMXTRI is always in caps.
- Printed output, file names and data-file headers never depend on the language.
- Logs stay English. Rust code is not changed.
- Work happens in the worktree `D:\Projects\kemxtri-i18n` on branch `feat/full-translation`. Another session may be working in the main checkout.

## Review Focus

- Switching the language on Settings with other pages already visited: every page shows the new language without a restart. Check that each component which renders text calls `useT()`.
- A backend error whose message has a slot holding another message ("Element 2: text size must be 3 to 72 pt.", "Name is required"): fully Indonesian, with no English left inside it.
- Counts of 1 in English ("1 wristband", "1 row") stay singular. Indonesian has no plural forms.
- Numbers in Indonesian: thousands separated by ".", decimals by ",", including mm values in the canvas inspector and on the Help page.
- An unknown backend message (a new Rust error with no template): shown in English, never blank or as a key.

---

### Task 1: i18n core

**Files:**
- Create: `src/lib/i18n/en/` and `src/lib/i18n/id/` area files, starting with `nav.ts` and `common.ts`; `src/lib/i18n/translator.ts`
- Modify: `src/lib/i18n/index.ts`, `src/lib/i18n/en.ts`, `src/lib/i18n/id.ts` (they merge the area files)

**Interfaces:**
- Produces:
  - `type Message = string | { one: string; other: string }`
  - `type MessageKey = keyof typeof en`
  - `type Translator = ((key: MessageKey, params?: Params) => string) & { rich(key, values: Record<string, ReactNode | ((chunk: ReactNode) => ReactNode)>): ReactNode; count(n: number): string; decimal(n: number, digits?: number): string; date(ms: number | null): string; dateTime(ms: number | null): string; bytes(n: number | null): string; language: Language; locale: string }`
  - `useT(): Translator` (the same object for each language)
  - `translate(key, params)` and `getTranslator(): Translator` for code outside React
  - `Params = Record<string, string | number>`. A numeric `count` param chooses the plural form. Numbers in params are formatted with `count()`.

- [ ] Step 1: Write `translator.ts`.
  - `makeTranslator(language)` fills `{name}` slots.
  - Plurals are chosen with `new Intl.PluralRules(locale).select(count)`. Locales: `en-GB` for dates and `en-US` for numbers (as today), `id-ID` for both.
  - `rich()` parses `<tag>…</tag>` and `{slot}` into React nodes.
  - Cache one translator per language.
- [ ] Step 2: Run a scratch script `scratchpad/i18n-check.ts` with `npx tsx`. It must print the following:
  - `count(10000)` is `10,000` (en) and `10.000` (id);
  - `decimal(0.1, 1)` is `0.1` and `0,1`;
  - the plural form gives `1 wristband` and `2 wristbands`;
  - `dateTime` gives `24 Nov 2026, 09:05` (en) and `24 Nov 2026, 09.05` (id).
- [ ] Step 3: Typecheck, lint and format pass. Commit.

### Task 2: Backend error messages

**Files:**
- Create: `src/lib/i18n/en/errors.ts`, `src/lib/i18n/id/errors.ts`, `src/lib/i18n/error-match.ts`
- Modify: `src/lib/ipc/errors.ts` (`commandErrorMessage`, `fieldError` translate)

**Interfaces:**
- Consumes: `getTranslator()`.
- Produces: `translateMessage(message: string): string`. It matches the message against each `errors.*` en template (`{slot}` becomes a lazy group; the full string must match). It then fills the id template, translating slot values recursively. An unmatched message is returned unchanged.

- [ ] Step 1: Templates for every UI-facing message listed in the spec's Rust inventory:
  - artwork, dataset, merge, projects (including the field labels "Name", "Description", "Category", "Material", "Quantity", "Project", "Wristband"), engine, export, and the src-tauri commands and workflows.
  - Log-only strings (`Started …`, `Backup saved: …` and so on) are left out.
- [ ] Step 2: The scratch script checks these messages:
  - `Name is required` → `Nama wajib diisi`;
  - `Element 2: text size must be 3 to 72 pt.` → Indonesian;
  - `A wristband named “X” already exists in this project` keeps `X`;
  - an unknown string is returned unchanged.
- [ ] Step 3: Typecheck, lint and format pass. Commit.

### Task 3: App shell and shared components

**Files:** `src/components/**` (data-table kit, header, history-nav, path-value, section-nav, window-controls, soon-page), `src/lib/format.ts` (its callers move to `t.count`, `t.date`, `t.dateTime` and `t.bytes`, and the file is deleted when no caller is left).

- [ ] Translate the copy and move the formatters. Typecheck, lint and format pass. Commit.

### Tasks 4–12: Pages, one area per task

Each task translates every string in its files. Constant arrays carry `labelKey`, and column definitions are built inside `useMemo([t])`. Toasts in callbacks use `translate()`. Each task passes typecheck, lint and format, and is committed.

- 4: Dashboard (`features/dashboard`, `routes/index.tsx`)
- 5: Projects: overview, project page, wristband modals, tabs, project file import/export (`features/projects`, `routes/projects/**`)
- 6: Artwork (`features/artwork`)
- 7: Data: import, add rows, Create Data, data table, lock (`features/dataset`)
- 8: Canvas (`features/canvas`)
- 9: Generate dialog and reprints (`features/generate`, `lib/ipc/generate.ts`)
- 10: History and Registry (`features/history`, `features/codes`, their routes)
- 11: Help (`features/help`, `routes/help.tsx`)
- 12: Settings (`features/settings`, `routes/settings.tsx`), launch screen and `routes/__root.tsx` (only if the other session's work there is committed)

### Task 13: Consistency pass and docs

- [ ] Step 1: Search `src/**/*.tsx` for capitalized English string literals and JSX text that do not come from `t()`. The expected leftovers are user data, KEMXTRI, file extensions, and printed labels.
- [ ] Step 2: Read `id/*.ts` against the glossary:
  - check each glossary term with grep (Gelang, Desain, Kanvas, Pratinjau, Lembar, Hasilkan, Cetak ulang);
  - check there are no leftover English terms (`Wristband`, `Artwork`, `Canvas`, `Preview`, `Sheet`, `Generate`) in values.
- [ ] Step 3: Update the README (language note, the maintenance rule for error templates) and the memory note.
- [ ] Step 4: Merge `feat/full-translation` into master (`--no-ff`), remove the worktree, and restart the dev app.
