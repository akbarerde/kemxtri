# Reprint by Sheet Range Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Reprint sheets "PAGE. a" to "PAGE. b" exactly as they were printed.

**Architecture:**

- The export module derives the printed layout from its runs.
- The Generate workflow builds the PDF page by page from that layout.
- The Generate dialog gets a third option.

**Tech Stack:** Rust (rusqlite, engine `SheetWriter`), React (TanStack Query), tauri-specta.

**Spec:** `docs/superpowers/specs/2026-11-25-reprint-sheets-design.md`

## Global Constraints

- No test files or tooling. Verify with scratch crates and CDP checks on
  `KEMXTRI_DATA_DIR` scratch data.
- UI copy and docs are in English.
- Gate:
  - `pnpm format`;
  - `pnpm turbo run typecheck lint build --force`;
  - `pnpm rust:lint`.
- Commit trailer: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

### Exact copy

- Messages:
  - "Reprints need the wristband locked from its last Generate."
  - "Choose sheets from 1 to {n}."
- Option label: "Reprint sheets". Description: "Exactly as printed, by
  the PAGE number on the sheet. Only the PDF is written."
- File names: `{base} sheet {a}.pdf` when a = b, else
  `{base} sheets {a}-{b}.pdf`.

## Review Focus

1. **Reprint after "New rows only", where a sheet spans the runs' edge**
   (the last partial sheet of "All rows", then the first new sheet). Each
   page gets its own run's rows.
2. **"New rows only" after a reprint** still starts after the last printed
   row.
3. **A reprint while unlocked, or past the last printed PAGE**, is refused
   with the exact messages.
4. **An old database or project file** migrates `export_runs` and keeps
   every run.
5. **A reprint whose PDF name already exists** prompts to replace.

---

### Task 1: export module — reprint scope and printed layout

**Files:**

- Modify:
  - `crates/modules/export/src/domain/run.rs`;
  - `application/{dto,facade,ports}.rs`;
  - `infrastructure/{migrations,sqlite}.rs`;
  - `lib.rs` (exports).

**Interfaces:**

- `ScopeDto::Reprint` (stored as `"reprint"`).
- Migration v2 rebuilds `export_runs` with
  `CHECK (scope IN ('all','new_rows','reprint'))`, copying every row and
  recreating both indexes.
- `RunRepository::all(wristband_id) -> Vec<RunRecord>`, oldest first
  (`generated_at_ms, id`).
- `domain::printed_layout(runs: &[(Scope, RunRange)]) -> Vec<RunRange>`:
  the newest `All` run and the `NewRows` runs after it. With no `All`,
  every non-reprint run.
- `domain::sheet_rows(layout, sheet, per_sheet) -> Option<(u32, u32)>`.
- `Exports::last_printed(id) -> Option<RunDto>` is the last run of the
  layout.
- `Exports::printed_sheets(id, first, last, per_sheet) -> Option<Vec<PrintedSheetDto { sheet, first_row, last_row }>>`
  is `None` when any sheet in the range is missing.

- [ ] **Step 1:** Implement.
- [ ] **Step 2:** `cargo check`, then the existing export tests:
      `cargo test -p kemxtri-export`.
- [ ] **Step 3:** Commit `feat(export): reprint runs and the printed sheet layout`.

### Task 2: Generate workflow

**Files:**

- Modify:
  - `apps/native/console/src-tauri/src/workflows/generate.rs`;
  - `commands/generate.rs`.

**Interfaces:**

- `SheetRangeDto { first: u32, last: u32 }`.
- `GeneratePlanDto.reprint_sheets: Option<u32>`.
- The `generate` command gains `sheets: Option<SheetRangeDto>` (required
  for `reprint`).
- `GenerateResultDto.data_path: Option<String>`.
- `Job` holds `pages: Vec<(page_no, start_index, count)>` over `rows`.

- [ ] **Step 1:** Implement:
  - "New rows only" is computed from `last_printed`;
  - a reprint reads rows `first_row(a)..=last_row(b)`;
  - its pages come from `printed_sheets`;
  - it writes and records the PDF only, with no lock or status change.
- [ ] **Step 2:** Commit `feat(console): reprint sheets as printed`.

### Task 3: Generate dialog

**Files:**

- Modify:
  - `src/features/generate/generate-dialog.tsx`;
  - `src/lib/ipc/generate.ts`.

- [ ] **Step 1:** Implement:
  - the radio option with two number inputs;
  - validation;
  - file names;
  - the done message without a data file.
- [ ] **Step 2:** Commit `feat(console): Reprint sheets in the Generate dialog`.

### Task 4: Verify and finish

- [ ] CDP on scratch data:
  1. 45 rows, "All rows" (sheets 1–2).
  2. Quantity raised to 65 while locked, then "New rows only" (sheet 3).
  3. Reprint sheets 2–3: a scratch crate rasterizes the reprint's pages and
     compares them pixel-equal with page 2 of the first PDF and page 1 of
     the second.
  4. The plan still offers no new rows; the dashboard counts the sheets.
  5. Refusals: unlocked, out of range.
  6. The UI option end to end.
- [ ] README (Generate paragraph), gate, self-review, fast-forward master,
      memory.
