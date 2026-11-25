# Reprint by sheet range (Design)

> Brings back the original spec's "a sheet range for reprints"
> (`2026-11-23-wristband-vdp-design.md`, call 7). The flow redesign put it
> off ("Reprints by sheet range (later)"). The user asked to continue
> ("Lanjutkan"). The decisions marked _(call)_ are mine; the user can
> correct them.

## Intent

A sheet jams or misprints on the press. The operator reads its "PAGE. n"
label and prints just those sheets again. The reprint must match the
printed sheets exactly: same wristbands in the same slots, same codes and
same PAGE labels.

## Goals

- From the Generate dialog, the operator reprints sheets "PAGE. a" to
  "PAGE. b" of what was printed.
- Each reprinted sheet is identical to the printed one.

## Non-goals

- Printing part of a job before its first Generate, for proofs or batches.
- Reprinting single wristbands (slots).
- Changing the Preview's Sheets view. It keeps showing what "All rows"
  writes.

## Anti-goals

- A reprinted sheet that differs from the printed one: other rows, other
  slots or another PAGE number.
- A reprint that changes what "New rows only" offers.

## Decisions

### What a sheet number means

**Sheets are numbered as printed** _(call)_.

- The printed output is the latest "All rows" run plus the "New rows only"
  runs after it. "New rows only" starts on a new sheet, so after one, PAGE
  numbers no longer follow the all-rows layout.
  - Example: 45 rows give sheet 2 = rows 31–45.
  - New rows 46–65 then go on sheet 3.
- A reprint of sheet _k_ takes _k_'s rows from the run that printed it.

### When it is offered

**Only while the wristband is still locked from those runs** _(call)_.

- Unlocking allows changing the data or the canvas, so the printed sheets
  could no longer be reproduced.
- The range must be within 1 to the highest PAGE printed.
- Otherwise the dialog doesn't show the option, and the command refuses
  with one of these messages:
  - "Reprints need the wristband locked from its last Generate."
  - "Choose sheets from 1 to {n}."

### What it writes

**Only the PDF** _(call)_. The codes went out with the original run.

- File name:
  - `<project>-<wristband> sheet 5.pdf`;
  - `<project>-<wristband> sheets 3-7.pdf`.
- The existing-file prompt works as for other runs.

### Record

The reprint is logged as a run with scope `reprint` and its sheet and row
range.

- Its sheets count in the dashboard, because they were printed.
- It doesn't change the lock, the status or "New rows only". That option
  still follows the last "All rows" or "New rows only" run.

### UI

The Generate dialog gets a third option after the rows options:

```
( ) New rows only (46–65)      On new sheets, from PAGE. 3.
( ) All rows (1–65)
( ) Reprint sheets  [ 2 ] to [ 3 ]   of PAGE. 1–3
    Exactly as printed, by the PAGE number on the sheet. Only the PDF is written.
```

- The fields take whole numbers.
- Out-of-range values show an error, and Generate stays disabled.
- The default selection doesn't change: "New rows only" when offered,
  otherwise "All rows".

## Architecture

- **export module:**
  - `Scope::Reprint`;
  - a migration that rebuilds `export_runs` with the new CHECK;
  - a pure `printed_layout(runs)` (the newest `All` run and the
    `NewRows` runs after it);
  - `sheet_rows(layout, sheet, per_sheet)`;
  - facade `last_printed(id)` and `printed_sheets(id, first, last,
per_sheet)`.
- **Composition root:**
  - `generate::plan` takes "New rows only" from `last_printed` and adds
    `reprint_sheets` (the highest PAGE, while locked);
  - `generate::generate` takes an optional sheet range and builds the PDF
    page by page from the printed rows.
- **Console:** the Generate dialog option.
  - `GenerateResultDto.dataPath` becomes optional.

## Approaches considered

|           | Option                | Trade-off                                                 | Picked     |
| --------- | --------------------- | --------------------------------------------------------- | ---------- |
| Numbering | **As printed (runs)** | Matches the PAGE on the paper after "New rows only"       | **Picked** |
|           | All-rows layout       | Simpler, but wrong after "New rows only"                  |            |
| Unit      | **Sheets**            | The operator reads PAGE off the damaged sheet             | **Picked** |
|           | Rows                  | Needs a code lookup first                                 |            |
| Log       | **Recorded as a run** | Dashboard counts printed material; history stays complete | **Picked** |
|           | Not recorded          | No trace of what was printed                              |            |
