# Export History, Code Registry and Help Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the three shell pages the original spec named and M1 hid: Export History, Code Registry and Help.

**Architecture:**

- Read-only module queries: export `all_runs`; dataset `search_codes` and `code_totals`.
- A composition-root workflow joins names from the projects module.
- There are three new routes.

**Tech Stack:** Rust (rusqlite), React (TanStack Router/Query/Table), tauri-specta.

**Spec:** `docs/superpowers/specs/2026-11-25-history-registry-help-design.md`

## Global Constraints

- No test files or tooling. Verify with CDP on `KEMXTRI_DATA_DIR` scratch data.
- Stop the user's dev app before editing code.
- UI copy is in English. Nav labels are also in Indonesian through `lib/i18n`.
- Gate:
  - `pnpm format`;
  - `pnpm turbo run typecheck lint build --force`;
  - `pnpm rust:lint`.
- Commit trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Runs and codes of a deleted project.** They still list, with "Deleted".
2. **A search for a code with lowercase letters, or with part of a code.**
   It still finds it.
3. **A search with more than 50 matches.** It shows 50 and the "Type more"
   note.
4. **A retired code.** It shows no row and the status "Retired".
5. **Many runs.** Paging and the filter keep working.

---

### Task 1: Backend queries and commands

**Files:**

- `crates/modules/export/src/{application/facade.rs,application/ports.rs,infrastructure/sqlite.rs}`
- `crates/modules/dataset/src/{application/facade.rs,application/ports.rs,application/dto.rs,infrastructure/sqlite.rs,lib.rs}`
- `apps/native/console/src-tauri/src/workflows/{history.rs,mod.rs}`
- `apps/native/console/src-tauri/src/commands/{history.rs,mod.rs}`
- `apps/native/console/src-tauri/src/ipc.rs`

**Interfaces:**

- `Exports::all_runs() -> Vec<RunDto>`, newest first.
- `Datasets::search_codes(query: &str, limit: u32) -> CodeSearch { matches: Vec<IssuedCodeDto>, more: bool }`.
  - `IssuedCodeDto { code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms, row: Option<u32> }`.
  - The query is trimmed and uppercased.
- `Datasets::code_totals() -> CodeTotalsDto { active, retired }`.
- Commands:
  - `export_history() -> Vec<HistoryRunDto>` (`RunDto` fields + `project_name`/`wristband_name: Option<String>`);
  - `search_codes(query) -> CodeSearchDto { matches: Vec<CodeMatchDto>, more }`, where `CodeMatchDto` adds the names;
  - `code_totals() -> CodeTotalsDto`.

- [ ] Implement, `cargo clippy`, commit `feat(console): export history and code registry queries`.

### Task 2: Pages and navigation

**Files:**

- `src/routes/{exports,codes,help}.tsx`
- `src/features/history/{queries.ts,export-history-table.tsx}`
- `src/features/codes/{queries.ts,code-search.tsx}`
- `src/components/{app-sidebar.tsx,nav-main.tsx}`
- `src/lib/i18n/{en,id}.ts`

- [ ] Implement as the spec says, typecheck and lint, commit `feat(console): Export History, Code Registry and Help pages`.

### Task 3: Verify and finish

- [ ] CDP on scratch data:
  1. Two projects, Generate runs including a reprint.
  2. Delete one project.
  3. History: rows, names, "Deleted", filter.
  4. Codes: totals; exact, partial and lowercase search; a retired code;
     more than 50 matches.
  5. Help: content and folders.
  6. Nav in Indonesian.
- [ ] README (pages), gate, self-review, fast-forward master, memory.
