# KEMXTRI Console flow redesign (Design)

> Amends `2026-11-23-wristband-vdp-design.md`. Where the two disagree, this
> document wins. The sheet template, imposition rules, color, fonts and
> precision rules of the earlier spec still hold.

## Intent

The user (the print shop owner) asked on 2026-11-24 for a flow closer to a
free data merge:

1. Edit Project opens a modal.
2. Add Wristband opens a modal with Name, Description, Category, Material
   and Quantity; "Add Wristband" creates it.
3. A wristband page has two tabs, **Artwork** and **Data**:
   - Artwork: choose a file or drag and drop it; PNG, JPG or PDF, at most
     5 MB; then pick the security cut position (Left/Right).
   - Data: choose or drop an XLSX/CSV file, or **Create Data**: add columns,
     each one **UID** (prefix up to 4, hexadecimal up to 10),
     **Sequential Number** (prefix up to 4, up to 6 digits) or **Static**
     (letters and digits); as many columns as needed; "Create".
4. When artwork and data are complete, the wristband's **canvas** shows the
   artwork. "Add" an element, pick its mode and its source column, then set
   position, rotation, color, alignment, size and so on. "Save" shows a
   preview of the output PDF. "Generate" asks for a folder and writes the
   print-ready PDF and the data file (XLSX/CSV) there.

The user said "Mulai" (start) instead of answering design questions, so the
calls below marked *(call)* are mine; the user can correct them.

## Goals

- Any number of data columns per wristband, from a file or generated.
- Operator-placed fields on a canvas, bound to data columns, with the
  reference positions available as presets so the exact sample output can
  still be reproduced.
- What the preview shows is what the PDF prints (one Rust engine).
- One "Generate" step that writes the PDF and the data file to a folder.

## Non-goals (for now)

- Barcodes other than QR, images as canvas elements, curved text.
- Other sheet or wristband sizes (the sheet template stays data-driven).
- Reprints by sheet range (later), project export/import (M6).

## Anti-goals

- A field off its saved position, a QR that does not match its text, or a
  UID issued twice on this PC.
- An output that differs from the preview.
- Losing the earlier precision: the standard presets must reproduce the
  reference samples to the earlier spec's tolerances.

## Decisions

### Projects and wristbands

- **Edit Project** is a modal (name, description), opened from the project
  page.
- **Add Wristband** is a modal: Name (required), Description (optional, up to
  500 characters), Category (required, suggestions from earlier
  categories), Material (required, free text with suggestions from earlier
  materials) *(call: free text, because materials vary per supplier)*, and
  Quantity (1 to 100,000). "Add Wristband" creates it and opens its
  Artwork tab.
- The wristband page header has **Edit** (the same modal) and **Delete**.
  The Settings tab is gone.
- The add-on switches (QR code, sequential number) are gone: the canvas
  decides what is printed.
- Status: In progress → Ready (artwork, data and a saved canvas with at
  least one element) → Exported (after Generate).

### Artwork tab

- Choose a file or drop one: **PNG, JPG or PDF, at most 5 MB**.
- PDF: one page, not rotated; embedded as vector. A trim box of exactly
  225 × 20 mm ± 0.01 mm is placed as is.
- PNG/JPG: an image whose proportions are 225:20 within 1% is placed over
  the full 225 × 20 mm. Below 300 dpi at its placed size shows a warning,
  not an error. Images keep their color space (RGB or CMYK JPEG).
- **Auto-fit** (user decision, 2026-11-24): artwork of any other size is
  accepted, and the operator chooses at import how it goes on the
  wristband, changeable later on the Artwork tab (not while locked):
  - **Fill**: scaled proportionally until it covers 225 × 20 mm, centred,
    the overflow cut off ("4.5 mm cut from the left and right");
  - **Fit**: scaled proportionally until all of it shows, centred, the rest
    white paper ("12 mm of white at the top and bottom").
  The preview shows the result exactly as it prints.
- **Security cut position**: Left/Right, shown after the artwork, with the
  25 mm security-cut zone drawn on the preview.

### Data tab

- **Import**: choose or drop XLSX, XLS, ODS, CSV or TXT. The first sheet is
  read; every column is imported as text; the first row is a header when
  it looks like one (operator can toggle). Column names come from the
  header, or "Column A", "Column B", … Limits: 100,000 rows, 50 columns.
  Importing sets the wristband's quantity to the number of rows (quantity is
  then read-only with a hint, as in M3).
- **Create Data**: a column list; "Add Column" adds a row with a name and a
  format:
  - **UID**: prefix of 0 to 4 characters (A–Z, 0–9), then "-" when the
    prefix is not empty, then 4 to 10 uppercase hexadecimal characters
    (default 10). Example `VVIP-1E7BD98D6C`. Unique across every project on
    this PC (the issued-code registry); the format must allow at least 10×
    the quantity.
  - **Sequential Number**: prefix of 0 to 4 characters, "-" when not empty,
    then a zero-padded number of 1 to 6 digits (default 6) starting at a
    first number (default 1). Example `VVIP-000001`. The last number must
    fit the digits.
  - **Static**: 1 to 40 letters, digits and spaces, the same on every row.
  - Defaults *(call)*: prefix from the category (first 4 letters/digits,
    upper case); new columns are named "UID", "Sequential Number", "Static",
    then "… 2", "… 3". Names are required and unique per wristband. Up to
    20 columns *(call)*.
  - "Create" makes exactly Quantity rows. Changing the quantity later grows
    or shrinks created data (removed UIDs are retired, never reused).
- After import or create, the tab shows the data in the shared data table
  (all columns, server pages) with "Replace data" (confirm: replaced UIDs
  are retired) and "Export CSV".
- **Add rows** (user decision, 2026-11-24): imported data can grow from a
  second file. The import dialog then offers **Add after row N** (default
  for imported data) or **Replace**. The file's columns must match the
  data: same count and, with a header, the same names (ignoring case); the
  new rows follow the last row and the quantity grows by their count. Rows
  identical to a row already in the data are counted and shown as a
  warning ("12 of these rows are already in the data"), not refused.
  Created data grows by raising the quantity (fresh UIDs, continuing
  numbers). Adding rows is allowed while locked; replacing is not.
- **Lock**: after Generate, artwork, security cut, data and canvas are
  read-only until Unlock (confirmed), as in M3. Rows can still be added
  (above); existing rows never change.

### Canvas

- A third tab, **Canvas**, is enabled once artwork and data exist.
- The canvas shows the artwork at true proportions (rendered once by the
  engine) with the security-cut zone; elements are drawn on top in SVG for
  live editing, using the same fonts.
- **Add** → mode **Text** or **QR Code** *(call: the two the references
  use)*, then a **source column**. Also two presets placed exactly as in the
  reference samples for the current security cut: **Standard QR panel**
  (white 18 × 20 panel, 16 mm QR, code text under it) and **Standard number
  panel** (white 5 × 20 panel, text rotated 90°).
- Element properties (mm unless noted), in an inspector beside the canvas:
  - position X, Y (top-left of the element box), drag to move, arrow keys
    nudge 0.1 mm (Shift: 1 mm);
  - rotation in degrees (0–359), with 90° quick buttons;
  - Text: font (Geist Mono Bold, Geist Bold), size in pt, color,
    alignment (left, center, right) within its box width;
  - QR Code: size (square, at least 8 mm), color of the modules;
  - panel: an optional white knock-out rectangle behind the element with
    its own size and offset (how the reference panels are made);
  - colors are CMYK: K100 (default), White, or custom C/M/Y/K percentages.
- A record navigator (◀ 1 / 500 ▶) shows each row's values on the canvas.
- **Save** stores the layout and opens the **Preview**: the real output PDF
  pages rendered by the engine (sheet 1 first, sheet navigator), with a
  preflight list (a QR text that cannot be encoded at its size, text wider
  than its box, empty values).
- **Generate** (from the preview) offers **All rows** or, after rows were
  added to a generated wristband, **New rows only (N+1–M)** (user decision,
  2026-11-24): new rows start on a new sheet and "PAGE. n" continues from
  the last generated sheet.
- **Generate** → folder picker → writes
  `<project>-<wristband>.pdf` and the data file
  `<project>-<wristband>.xlsx` (or `.csv` when the data came from a CSV)
  *(call)* into that folder, with progress and cancel; then locks.

### Output

- Unchanged from the earlier spec: 455 × 315 mm sheets, 2 × 15 slots,
  orientation and order by security cut, "PAGE. n", frame marks, CMYK with
  the Japan Color 2001 Coated profile, text as outlines, blank unused slots.

## Approaches considered

| | Approach | Trade-off | Picked |
|---|---|---|---|
| Canvas editing | **A. SVG overlay in the frontend, engine renders the real preview** | Instant dragging; a separate final render on Save | **A** |
| | B. Re-render every change in Rust | Exactly the output while editing, but 30–60 ms per move | |
| Data storage | **Rows of text cells per wristband, plus column definitions** | Simple; generated columns are stored, not recomputed | **Picked** (sequential values are still recomputable) |
| | Keep M3's fixed QR/number columns | No arbitrary columns | Rejected by the request |

## Milestones

| # | Milestone | Done when |
|---|---|---|
| R1 | **Details & Data**: modals (project edit, wristband add/edit with Description and Material), tabs Artwork · Data, security cut in the Artwork tab, data columns (import any columns, Create Data with UID/Sequential/Static), data table, lock carried over | A wristband can be added from the modal, get imported or created data with several columns, and survive a restart |
| R2 | **Artwork formats and added rows**: PNG/JPG/PDF ≤ 5 MB, image proportions and dpi rules; Add after row N for imported data | PNG, JPG and PDF artwork preview and embed correctly; a second file adds rows without changing existing ones |
| R3 | **Canvas**: elements, presets, inspector, record navigator, Save → Preview with preflight | The standard presets reproduce the reference sample of one wristband within tolerance |
| R4 | **Generate**: imposition, PDF + data file to a folder, progress, lock, "New rows only" | All 8 reference sheets match; 10,000 rows ≤ 60 s |

## Left to the builder

- Crates for XLSX writing and image decoding, table layouts, migration
  details (the M3 dataset tables are replaced; the dev database has no user
  data in them on 2026-11-24).
- Exact inspector layout within `docs/DESIGN.md`.
