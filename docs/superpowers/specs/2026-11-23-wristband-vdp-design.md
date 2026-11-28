# KEMXTRI — Wristband Variable Data Merge & Imposition (Design)

> **Status:** Approved on 2026-11-23. Each milestone gets its own detailed
> implementation plan in `docs/superpowers/plans/`.
>
> **Amended 2026-11-24** by `2026-11-24-flow-redesign-design.md`: modals,
> Artwork · Data tabs, data columns (import or UID / Sequential / Static), a
> free canvas and Generate. Where they disagree, the redesign wins; the
> sheet, imposition, color, font and precision rules here still hold.

## Context

**Intent.** The user's print shop produces event wristbands: 225 × 20 mm bands
with a security-cut closure tab, an optional QR code, and an optional sequential
number. Today the variable-data work is done in **Adobe InDesign Data Merge**,
which:

- is slow on large jobs;
- has limited imposition;
- needs tricks for QR codes and numbering;
- requires InDesign licenses.

KEMXTRI replaces that workflow with a **Windows desktop app**: Tauri 2 shell,
TanStack frontend, and a Rust backend organized as a **modular monolith with
clean architecture**. Output must match the reference samples in
`docs/reference/` **exactly**. The user's requirement is "semua wajib akurat dan
presisi" (everything must be accurate and precise).

**Users.** Production operators on **one PC** in the user's own print shop.
There are no licenses, accounts, or multi-tenancy.

**Current repo.** pnpm + Turborepo monorepo:

- `apps/web/main` is a TanStack Start starter page.
- `packages/ui` holds the full shadcn/ui (base-nova) set, imported as
  `@workspace/ui/...`.
- `docs/DESIGN.md` is the design-system guide; the UI currently uses only Geist
  Variable.
- `docs/reference/` (untracked) holds 12 reference PDFs.
- There is no Rust code yet. Rust 1.100 and Node 26 are installed.
- UI copy and repo docs are in English.

### Goals

1. Run the user's flow end to end: Project, then Wristband, then Artwork, then
   Data, then Merge, then Export, producing a print-ready PDF without Adobe.
2. **Pixel-exact imposition** matching the reference samples. Every position is
   given below to 0.001 mm and checked against the reference PDFs.
3. Generate (or import) QR codes and sequential numbers, with configurable
   formats and **globally unique** random codes.
4. Make what is on screen exactly what prints: preview and export share one Rust
   rendering engine.
5. Be fast: **10,000 wristbands (334 sheets) → PDF in ≤ 60 s**. Artwork and
   static marks are embedded once and reused as XObjects.

### Non-goals (v1)

- A design editor. Artwork is imported, and any field other than QR and the
  sequential number (such as names or the sample's "WB-xx" labels) is out.
- Other sheet or wristband sizes. The sheet template is data-driven, so other
  sizes can be added later without code changes to the engine.
- Cut & stack ordering, duplex printing, or direct printing to a printer or RIP.
- Multi-PC use, accounts, spot colors, or macOS/Linux builds.

### Related: organizer web app (planned)

`apps/web/main` (**KEMXTRI for Organizers**) is a separate web app where event
organizers will order wristbands. As of 2026-11-23 it is only a TanStack
Start starter page ("Coming soon") on port 3001, sharing `packages/ui`.
Ordering, accounts, and the server it needs get their own design later; that
work will revisit the "one PC, local SQLite" decision above, because orders
must reach the production PC.

### Anti-goals

- A misprint of any kind:
  - a slot, panel, or text off its spec position;
  - the wrong orientation or order;
  - a QR code that does not match the text under it;
  - a duplicated code.
- Codes that change after printing. Reprints must be identical.
- Dependency on Adobe or other paid tools.

## Reference specification (measured from `docs/reference/*.pdf`)

All values are in mm. The origin is the **top-left of the sheet**. Measurements
came from the PDF content streams and are accurate to ±0.005 mm.

**Color and text, matched to the references.**

- The CMYK values are exactly as listed below, under a page `/DefaultCMYK` ICC
  profile **Japan Color 2001 Coated** (Adobe, about 557 KB uncompressed),
  copied from the references.
- The rendering intent is **RelativeColorimetric**, and overprint is off.
- K100 stays single-channel K, never four-color black.
- **All text is drawn as glyph outlines (paths)**, as in the references, so the
  PDF carries no font dependency for the RIP.
- The transparency blending space is CMYK.

### Sheet (`Template.pdf`, all `Sample Output *.pdf`)

- Page **455 × 315**, with MediaBox = CropBox = TrimBox and no bleed.
  Orientation is landscape.
- **Slots:** 2 columns × 15 rows = **30 per sheet**. Each slot is **225 × 20**,
  with no gaps.
  - Left column x = **2.5**, right column x = **227.5**. Row _r_ (0-based)
    y = **7.565 + 20·r**.
  - The grid sits 0.065 mm below exact center. The template marks share that
    offset, so **we reproduce it exactly**.
- **Security-cut zone:** the 25 mm at the closure end of each wristband, which
  always faces the sheet center.
- **Marks** (all K100):
  - **Tick lines:** vertical 1 pt (0.353 mm) strokes at x = 202.5, 227.5, and
    252.5. Top ticks span y 2.565–5.065; bottom ticks span y 310.065–312.565.
  - **"PAGE. n":** at the top-left (left edge x = 2.5) and top-right (right edge
    x = 452.5), cap band y 2.584–4.588 (cap height 2.004). Font **Geist Bold**,
    about 8 pt. Note that _n_ changes per sheet.
  - **"← LEFT →" and "← RIGHT →":** centered on the column centers (x = 115.0
    and 340.0). The arrows are 10 mm long; the static geometry comes from the
    template.
  - **"PROPERTY OF KEMXTRI":** centered on each column center, at the bottom
    (y about 310.04–312.13).
- **Static frame asset:** `sheet-frame.pdf` is `Template.pdf` with the two
  "PAGE. 1" labels removed. It is prepared once, embedded per sheet as an
  XObject, and the engine draws "PAGE. n" on top.

### Orientation & order

| Security cut                                   | Left column  | Right column |
| ---------------------------------------------- | ------------ | ------------ |
| **Left** (closure at the artwork's left end)   | rotated 180° | upright      |
| **Right** (closure at the artwork's right end) | upright      | rotated 180° |

- **Order on a sheet:** the left column is filled first (records 1–15), then
  the right column (16–30). Within a column the order follows the wristband's
  own reading direction: the upright column goes top → bottom on the sheet, and
  the rotated column goes bottom → top on the sheet.
- **Across sheets:** sheet _k_ holds records 30·(k−1)+1 … 30·k, labeled
  **"PAGE. k"**.
- **Last sheet:** unused slots stay **completely blank** (no artwork).

### Add-on placement

Positions are local to a wristband shown upright (225 × 20, origin top-left).

| Element (W × H)                                  | Left security cut x | Right security cut x |
| ------------------------------------------------ | ------------------- | -------------------- |
| QR panel (18 × 20)                               | 25 – 43             | 182 – 200            |
| Sequential-number panel (5 × 20), when QR is on  | 220 – 225           | 0 – 5                |
| Sequential-number panel (5 × 20), when QR is off | 25 – 30             | 195 – 200            |

**Panels** are white knock-outs (CMYK 0/0/0/0, overprint off) drawn over the
artwork, at y 0–20.

**QR panel contents** (`QR Code.pdf`, panel-local):

- **Symbol:** fills the **16 × 16 square at (1, 1)**, with 1 mm white margin on
  the left, top, and right. Modules are K100.
  - The samples carry a solid K100 placeholder square there. Real symbols must
    have a module bounding box equal to that square.
- **Code text:** the same string the QR encodes.
  - Font **Geist Mono Bold 5 pt**: cap height **1.252**, character pitch
    **1.059**.
  - Centered by advance width on x = **9.0279**, with the baseline at
    y = **18.9943**.
  - Those values were measured over all 120 sample slots. The rounded 9.0 /
    19.0 would miss the 0.02 mm glyph tolerance.
  - Color K100.
- **QR encoding:** EC level **Q**, mode chosen automatically. The symbol must be
  **Version 1** (21 modules, 0.762 mm each). For example, 15 alphanumeric
  characters fit; anything denser is rejected by the engine.

**Sequential-number panel contents** (`Sequential Number.pdf`):

- The text is rotated **90° counter-clockwise** (reads bottom → top on the
  upright wristband).
- It is centered along the panel by advance width at **9.9650** mm from the panel
  top, measured over all 120 sample slots. Its cap band is centered across the
  panel on x = **2.5**.
  - 2026-11-28, user decision: the app's **standard number preset no longer
    copies this sample**. It is Geist Mono Bold **6 pt**, its box fitted to the
    ink of the sample value and centered on y = 10 and x = 2.5 (right cut) or
    222.5 (left cut) with a QR, 197.5 or 27.5 without one. It is rotated 90°
    on a white background 1 mm larger than the ink on every side. Static text
    uses the same preset, unrotated, at the band's center (x = 112.5). The QR
    preset still matches the reference.
  - Loading never moves a saved layout. Opening an unlocked wristband's canvas
    fits older text boxes to their text, saved like any edit; an exported
    (locked) wristband's layout is never changed, so reprints and "New rows
    only" match what was printed.
- Font **Geist Mono Bold 7 pt**, cap height **1.753**, pitch **1.482**, K100.
- Text of any length is centered on these points. The samples only show
  15-character QR texts and 11-character numbers.

**Artwork** (`Artwork.pdf`):

- Size **225 × 20** (TrimBox).
- Content: a CMYK axial gradient (C20 K60 → C20 K80) plus white letters at
  **20% opacity**.
- It is embedded **as-is** as a PDF XObject, clipped to the slot, and rotated
  180° when the column calls for it. Artwork whose trim box is not
  225 × 20 ± 0.01 mm is **rejected** with a clear message.

**Font weights (pinned 2026-11-24).** The fonts are **Geist v1.9.2 Bold**, and
both were confirmed against the samples:

- GeistMono-Bold matches the QR and number glyphs: V ink width 560 units, I 452,
  and side bearings within 0.0001 mm.
- Geist-Bold matches "PAGE. 1": P is 557 units at 8 pt.

The engine bundles exactly these files (`crates/engine/assets/README.md`).

### Code formats (configurable per wristband)

- **QR code:** `prefix` + random part. Defaults: prefix `"<Category>-"` (sample
  `VVIP-`), charset uppercase hex `0-9A-F`, length **10**. Example:
  `VVIP-1E7BD98D6C`.
- **Sequential number:** `prefix` + zero-padded number. Defaults: prefix
  `"<Category>-"`, **6** digits, start **1**. Example: `VVIP-000001`.
- **Random parts** come from the OS CSPRNG (`rand` 0.10), sampled without
  bias. Every generated code is checked against a **global registry**
  (`dataset_issued_codes`) across all projects on this PC.
  - The registry key is (code, wristband), with an index on the code,
    because an import may repeat another project's code (a warning only).
  - A _generated_ code must not appear in the registry at all.
  - Codes are never deleted from the registry; they are marked `retired`.
- **Charsets** for the random part: `hex` `0-9A-F` (default), `digits`
  `0-9`, and `alphanumeric` `0-9A-Z` without `I` and `O` (never misread as
  1 and 0). The random part is 4–14 symbols, and a format must allow at
  least ten codes per code needed.
- **Sequential numbers are not stored per record.** Record _n_ reads
  `prefix + zero-pad(start + n − 1, digits)`; the stored format locks with
  the rest. Numbers never grow past `digits` (1–9).
- **Length limits (user decision: reject, never shrink).** Type size is always
  exactly the reference size.
  - 2026-11-28: superseded by the canvas. Each text element has its own size
    and box, and Preview and Generate list the rows whose value doesn't fit,
    per element, instead of a fixed character limit per format.
  - The QR text may be at most **15 characters** (16 mm usable ÷ 1.059 pitch).
  - The sequential number may be at most **11 characters** (it keeps the
    reference's 1.935 mm end margins in the 20 mm panel).
  - The format editor shows live "fits / too long" feedback and blocks saving a
    format that is too long.
  - Imported codes that are too long, or that contain characters outside the QR
    alphanumeric set, are rejected with the row numbers listed. Cells are
    trimmed and empty cells skipped, but nothing else changes: lowercase is
    an error, never upper-cased, so codes match the client's list exactly.
  - Uppercase letters, digits, and `-` stay within 15 characters, so the QR
    always fits **Version 1, level Q**.
- **Imports** (CSV/XLSX column from a client's ticketing system, or
  paste/manual):
  - Codes must be unique **within the project**.
  - A collision with a code from _another_ project only raises a **warning**,
    because clients may resend the same list.
  - Imported codes are recorded in the registry with `source = imported`.
  - The row count sets Quantity. For imported or typed codes the code count
    _is_ the quantity: Settings refuse a different one, and the Data step
    replaces the codes or appends more.
  - For generated codes, a quantity change appends new codes or retires the
    extra ones; existing records keep their codes.
- **Lock after first export** _(Claude's call)_.
  - The wristband's artwork, security cut, add-ons, nudges, formats, and codes
    become read-only, so reprints (by sheet range) are identical without any
    versioning.
  - "Unlock" requires explicit confirmation and logs the action.
  - Raising Quantity while locked **appends** records (continuing the numbers;
    new codes) and keeps existing ones.
  - Lowering Quantity requires unlocking, and the removed codes are retired,
    never reused.
- **Code list export** _(Claude's call)_: CSV, UTF-8 without a BOM, CRLF
  line endings, comma-separated, with the header
  `no,sequential_number,qr_code`; a column whose add-on is off stays empty.
  Its columns can be adjusted once the gate scanner's format is known.
- **Lock in M3.** The lock state, its guards and Unlock exist from M3;
  export (M5) is what locks a wristband.

## User flow

```
Create Project (Name, Description)
 └─ Add Wristband (Name, Category, Quantity)
     ├─ 1 Artwork   import 225×20 PDF (validated)
     ├─ 2 Data      Security cut: Left|Right · Add-ons: [QR] [Sequential]
     │              QR: Generate | Import | Manual   Sequential: prefix/digits/start
     ├─ 3 Merge     master canvas (one wristband) with standard add-on positions;
     │              record navigator; optional mm nudge + "Reset to standard"
     └─ 4 Export    preview sheets → PDF (all sheets, or a sheet range for reprints)
```

UI sketch of the merge step (English UI copy):

```
┌ Festival 2026 › VVIP ─ ① Artwork ② Data ③ Merge ④ Export ──────────────┐
│ ┌security cut┬──QR──┬─────────────── artwork ──────────────────────────┐ │
│ │░░░ 25 mm ░░│▦ QR ▦│ W R I S T B A N D                                │ │
│ │░░░░░░░░░░░░│VVIP-1E7B…│                                         000001║│ │
│ └────────────┴──────┴──────────────────────────────────────────────────┘ │
│  ◀ Record 1 / 500 ▶   Security cut ◉ Left ○ Right   [✓] QR [✓] Sequential│
│  Sheets: 17 (last sheet 20/30)                     [Reset to standard]   │
└──────────────────────────────────────────────────────────────────────────┘
```

## Approaches (decided with the user)

| Decision          | Options considered                                                                 | Picked & why                                                                                                                                                                         |
| ----------------- | ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Template source   | PDF + fields · full design editor · IDML import                                    | **Import artwork, then place standard add-ons on one master canvas.** The user first chose a full editor, then simplified it to one master canvas; the references fix the positions. |
| Imposition        | Auto N-up grid · **fixed sheet template**                                          | **Fixed template measured from the references.** It is data-driven, so new templates can be added later.                                                                             |
| Preview/render    | **A. One engine in Rust** · B. Web canvas draws the preview and Rust draws the PDF | **A.** The preview is a raster of the very PDF that export writes, so screen and print are identical. Accepted trade-off: field contents refresh after a re-render (tens of ms).     |
| Backend structure | **X. One crate per module** · Y. one crate per layer per module · single crate     | **X.** About 8 crates. The compiler enforces module boundaries; layer direction is a reviewed convention.                                                                            |
| Frontend          | **TanStack Router SPA** · TanStack Start in SPA mode                               | **Router SPA**, because Tauri serves static files and Start's SSR and server functions would go unused.                                                                              |
| Shell / storage   | Tauri 2 · Electron · pure-Rust GUI; local SQLite · shared DB                       | **Tauri 2 + local SQLite**, because the app runs on one PC.                                                                                                                          |
| UI base           | Hand-built layout · **shadcn block `dashboard-01`**                                | **`dashboard-01`** (user decision): a ready sidebar, header, KPI, chart, and table shell on the existing design system.                                                              |
| Print fonts       | System fonts · **bundled**                                                         | **Bundled Geist and Geist Mono static TTFs** (OFL, loaded with `include_bytes!`), so output never depends on what is installed on the PC.                                            |

## Architecture

### Repository layout

```
kemxtri/
├─ Cargo.toml                       # Rust workspace: crates/**, apps/native/console/src-tauri
├─ apps/native/console/                    # renamed from apps/web/main
│  ├─ src/routes/  src/features/<module>/  src/lib/ipc/bindings.ts (generated)
│  └─ src-tauri/                    # composition root: wiring, commands, workflows, db
├─ crates/
│  ├─ kernel/                       # IDs, Mm/Pt, geometry, Cmyk, errors, Clock
│  ├─ engine/                       # print engine + bundled fonts + sheet-frame.pdf
│  └─ modules/{projects,artwork,dataset,merge,imposition,export}/
├─ docs/reference/                  # committed: the 12 reference PDFs (spec + verification reference)
└─ packages/ui/                     # design system (adds Geist Mono + Bricolage Grotesque)
```

### Rust crates

| Crate                           | Responsibility                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `kernel`                        | Typed IDs (UUID v7), `Mm`/`Pt` (f64, converted to pt only at the PDF boundary), `Rect`/`Size`/`Point`/`Transform`, `Cmyk`, base errors, `Clock`. No IO.                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `engine`                        | Bundled fonts; measurement and **text as glyph-outline paths** (`skrifa`); QR as **vector** modules (`qrcode`); PDF composition with `pdf-writer`, with artwork embedded once as a Form XObject via `hayro-write` (its transparency group uses the Japan Color CMYK space), the frame XObject, and panels; DefaultCMYK ICC; sheet assembly; PDF→RGBA rasterization behind a `Rasterizer` trait (`hayro`). Pure library, no business rules. _krilla was dropped (2026-11-24): it hard-codes an RGB color space on embedded pages and its transparency groups, which would blend the artwork's transparency in RGB._ |
| `projects`                      | Project and Wristband aggregates (Name, Category, Quantity, security cut, add-on flags, step status).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `artwork`                       | Import, 225 × 20 validation, TrimBox handling, content-addressed asset store, thumbnail.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `dataset`                       | Code formats, generators (sequential and random), import (`csv`, `calamine`), manual entry, validation, issued-code registry, lock state, codes CSV export.                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `merge`                         | Placement presets (the add-on table above), per-wristband nudges, the preview use case.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `imposition`                    | `SheetTemplate` definition (seeded with the standard template), **pure** slot-assignment function (record → sheet, slot, rotation), page labels.                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `export`                        | Preflight, streaming export (sheet by sheet), progress, cancel, sheet ranges, export-run log.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `apps/native/console/src-tauri` | Composition root: SQLite (`rusqlite`, bundled, WAL) plus per-module migrations, adapter wiring, thin `#[tauri::command]` + `#[specta::specta]` handlers, typed progress events, and cross-module workflows.                                                                                                                                                                                                                                                                                                                                                                                                        |

### Clean-architecture rules

- **Inside each module:**
  - `domain/` is pure: no serde, IO, `rusqlite`, `tauri`, `kemxtri_engine`, or
    `std::fs`.
  - `application/` holds use cases, **ports** (traits), and DTOs
    (`serde` + `specta::Type`).
  - `infrastructure/` holds the adapters.
  - `lib.rs` exports only the application API, `migrations()`, and a
    constructor.
- **Modules never depend on each other.** A consumer declares its own port (for
  example `export::WristbandJobSource`), and the composition root implements it
  by calling the other modules' public APIs. Only `kernel` and `engine` are
  shared.
- **Each module owns its tables** (prefixed with the module name). Modules
  refer to each other only by ID: no cross-module joins or foreign keys.
  Cascades run as workflows in the composition root.
- **These rules are checked in code review.** The repo has no automated
  architecture tests (see "Verification").

### IPC & frontend

- **Bindings:** tauri-specta generates `bindings.ts`, and the frontend never
  calls `invoke` with string names.
- **Long jobs** use typed progress `Channel`s and a cancel command.
- **Preview PNGs** return as a base64 string inside a typed DTO and are shown
  with a `data:` URL. `tauri::ipc::Response` has no `specta::Type`, so raw bytes
  cannot appear in the generated bindings.
- **Frontend stack:** TanStack Router (file routes), Query (wraps the bindings),
  Table + Virtual (code list of 10k+ rows), and Form.
- **Routes:**
  - `/` — projects;
  - `/projects/$projectId`;
  - `/projects/$projectId/wristbands/new`;
  - `/projects/$projectId/wristbands/$wristbandId/{artwork,data,merge,export}`.
- **UI fonts:**
  - Geist (body), Geist Mono (codes and numbers), Bricolage Grotesque
    (headings), via `@fontsource-variable/*` in `packages/ui`.
  - Update `globals.css` (`--font-heading`, `--font-mono`) and
    `docs/DESIGN.md` §4 accordingly.

### App shell: shadcn block `dashboard-01` (user decision)

The UI is built on the shadcn block **`dashboard-01`**.

**Install.** Run `npx shadcn@latest add dashboard-01` **from `apps/native/console`**,
following the shadcn monorepo rule.

- UI primitives go to `packages/ui`. They already exist there, so **decline
  overwrites** to keep them identical to the registry.
- Block components go to `apps/native/console/src/components/`: `app-sidebar`,
  `nav-main`, `nav-documents`, `nav-secondary`, `nav-user`, `site-header`,
  `section-cards`, `chart-area-interactive`, `data-table`.
- The CLI also installs the block's dependencies (`@tanstack/react-table`,
  `@dnd-kit/*`, `zod`, `recharts`, …).

**Post-install fixes**

- Repoint `@/hooks/use-mobile` imports to `@workspace/ui/hooks/use-mobile`, and
  delete any duplicate hook created in the app.
- Convert the block's Next.js page (`app/dashboard/page.tsx`) into TanStack
  Router routes.
- Replace `data.json` with real data from the bindings.
- Add a note to `docs/DESIGN.md` §15: blocks are added from the app path, and
  primitives stay in `packages/ui`.

**Layout.** `__root.tsx` holds `SidebarProvider` → `AppSidebar` +
`SidebarInset` → `SiteHeader` + `<Outlet/>`. Every page, including the
wristband wizard, renders inside this shell.

**Mapping of block parts to KEMXTRI** _(Claude's calls)_:

| Block part                                  | KEMXTRI use                                                                                                                                                                                                                                                                             |
| ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `AppSidebar` header                         | "KEMXTRI" brand                                                                                                                                                                                                                                                                         |
| `NavMain` + "Quick Create" button           | **New Project** button; items: Dashboard, Projects, Code Registry, Export History                                                                                                                                                                                                       |
| `NavDocuments`                              | **Recent projects**                                                                                                                                                                                                                                                                     |
| `NavSecondary`                              | Settings, Help                                                                                                                                                                                                                                                                          |
| `NavUser`                                   | Removed (no accounts). Its slot shows the app version and data folder.                                                                                                                                                                                                                  |
| `SiteHeader`                                | Page title and breadcrumb (Project › Wristband › Step)                                                                                                                                                                                                                                  |
| `SectionCards` (4 KPIs)                     | Active projects · Wristbands in progress · Codes issued · Sheets exported (30 days)                                                                                                                                                                                                     |
| `ChartAreaInteractive` (7/30/90-day toggle) | Sheets and wristbands exported per day, from the export log                                                                                                                                                                                                                             |
| `DataTable` (tabs + row drawer)             | Wristbands across projects. Columns: Wristband, Project, Category, Qty, Security cut, Add-ons, Step/Status, Updated. Tabs: All / In progress / Ready to export / Exported. The drawer is a wristband quick view with "Open". Drag-to-reorder is removed because it has no meaning here. |
| `/` route (dashboard page)                  | Dashboard overview. `/projects` reuses `DataTable` for the project list.                                                                                                                                                                                                                |

**Backend for the dashboard.** A read-only `dashboard_overview` query lives in
the composition root's workflows. It aggregates the public APIs of `projects`,
`dataset` (issued-code count), and `export` (export-run stats). No module
depends on another.

### Persistence

- `%APPDATA%\KEMXTRI\kemxtri.db` (SQLite) and `%APPDATA%\KEMXTRI\assets\`
  (artwork keyed by hash).
- Codes and settings are stored at creation or import, so reprints are
  byte-identical in content.

## Verification

**No test files are committed** (user decision, 2026-11-23): the monorepo
holds no `*.test.*` files, test crates, `#[cfg(test)]` modules, or test
runners. Precision is still verified on every milestone, with **throwaway
scripts kept outside the repo** (in the session scratchpad), and the results
are reported when the milestone is handed over.

What those checks cover:

1. **Spec values.** Slot assignment for records 1, 15, 16, 30, 31, and 10,000
   under both security cuts gives the expected sheet, column, row, and
   rotation. Panel rectangles for all 8 variants equal the table above.
2. **Reference geometry.** Extract filled and stroked path bounding boxes from
   generated PDFs the same way they were measured for this design. For each of
   the **8 sample variants**, a 30-record sheet with the sample codes must match
   the reference within **0.005 mm** (slots, panels, QR square, ticks,
   "PAGE. 1"), and text glyph boxes within **0.02 mm**.
3. **Order.** The sequential and QR strings per slot match the reference order
   (VVIP-000001 … 000030 at the measured slots).
4. **QR scan.** Every generated QR decodes to the printed text, plus a manual
   scan with a phone and the gate scanner, because the 1 mm quiet zone is
   below the 4-module standard. If the scanner struggles, add a "QR inset"
   option.
5. **Visual diff.** Rasterize ours and the reference at 300 dpi with variable
   content masked: at most 0.1% differing pixels.
   - _User decision, 2026-11-25:_ artwork stays placed by its TrimBox, the
     print standard.
   - The reference `Artwork.pdf` draws its content 0.075 mm off its own trim
     box, and InDesign placed it by content bounds. That offset alone
     accounts for the 0.9% difference against the samples.
   - With the content aligned the difference is 0.00–0.03%, so the target
     holds for artwork exported at exactly 225 × 20 mm trim, preferably with
     bleed.
6. **Repo checks:** `pnpm rust:lint` (Clippy with `-D warnings`, rustfmt),
   `pnpm typecheck`, `pnpm lint`, `pnpm build`, and running the app.

## Milestones

Each milestone gets its own `superpowers:writing-plans` plan and is verified
as described in "Verification" (no committed tests).

| #   | Milestone                                                                                                                                                                                                                                                                                                                                        | Done when                                                                                 |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------- |
| M0  | **Foundation.** Convert the TanStack Start starter into the Router SPA now at `apps/native/console` and add Tauri 2; Cargo workspace, `kernel`, SQLite and migrations, tauri-specta, scripts. Commit `docs/reference/`. Add UI fonts. **Install the `dashboard-01` block as the app shell** (sidebar, header, routes), still on its sample data. | The Tauri window shows the dashboard-01 shell; a typed ping round-trips; all checks pass. |
| M1  | **Projects & Wristbands.** CRUD plus wristband settings (security cut, add-ons). Wire the dashboard to real data: KPI cards, recent projects, the wristband `DataTable`, and the New Project quick-create.                                                                                                                                       | Data survives a restart; the dashboard shows live counts.                                 |
| M2  | **Engine core + Artwork.** Bundled fonts, artwork import and validation, a single-wristband render with panels, QR, and text, and the rasterized preview. Pin the font weights.                                                                                                                                                                  | One wristband matches the references in all 4 add-on × 2 security-cut variants.           |
| M3  | **Dataset.** Formats, generators, registry, import/manual entry, lock, codes CSV.                                                                                                                                                                                                                                                                | 10k unique codes, no cross-project duplicates.                                            |
| M4  | **Merge UI.** Master canvas, record navigator, nudges and reset.                                                                                                                                                                                                                                                                                 | The preview of record N equals the export of record N.                                    |
| M5  | **Imposition & Export.** Frame asset, slot assignment, "PAGE. n", streaming export, sheet ranges, preflight, export log.                                                                                                                                                                                                                         | All 8 reference sheets match; 10k export ≤ 60 s; every QR decodes to its text.            |
| M6  | **Polish.** Project export/import, backup, NSIS installer, performance.                                                                                                                                                                                                                                                                          | Clean-PC install; full flow completes.                                                    |

**M6 clean-PC check (2026-11-25).** The v0.1.0 installer was tested in Windows
Sandbox (Windows 11 Enterprise 26100, WebView2 158 preinstalled):

- The silent per-user install exited 0, and the Start menu and Desktop
  shortcuts were created.
- The app started on empty data.
- The full flow ran through the app's own commands and completed:
  1. project and wristband (60 rows);
  2. PNG artwork;
  3. UID and Sequential data;
  4. the QR panel layout;
  5. preview with no problems;
  6. Generate (2 sheets, PDF + XLSX, status Exported);
  7. reprint of sheet 2;
  8. Export History (2 runs).

In the Sandbox, WebView2 takes DevTools arguments only from the machine-wide
policy key `HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments`.
That affects only the check harness, not the app.

The startup error dialog was checked on the production PC the same day. It
stays open until OK.

## Calls made by Claude (please check while reading)

1. Reproduce the 0.065 mm vertical grid offset from the template exactly.
2. Use one Japan Color 2001 Coated DefaultCMYK profile, with text as outlines,
   to match the references.
3. Codes are locked after the first export; raising Quantity appends new
   records.
4. Imported duplicates from other projects raise a warning, not a block.
5. The codes CSV format is `no,sequential_number,qr_code`.
6. Add-on positions use the standard presets, and per-wristband mm nudges come
   with "Reset to standard".
7. Reprints are chosen by sheet range, and export produces one PDF per
   wristband.
8. Print fonts are bundled in the app, not read from the system.
9. The 60 s performance target assumes a typical 4+ core PC with an SSD; it is
   measured on the production PC in M5.
10. The `dashboard-01` parts are repurposed as described in "App shell":
    `NavUser` is removed, drag-to-reorder is removed, and the KPIs and chart are
    driven by the export log.

## Left to the builder

- Crate versions and the threading model.
- The exact `pdf-writer` / `hayro-write` calls used for rotation and clipping.
- Preparation of `sheet-frame.pdf` (stripping the "PAGE. 1" paths, then
  checking it against `Template.pdf`).
- Export file naming.
- Wizard styling within `docs/DESIGN.md`.

## Reuse from the existing repo

- `packages/ui` components:
  - `sidebar`, `table`, `dialog`, `field`, `input`, `combobox`, `select`,
    `tabs`, `toggle-group` (security cut), `switch` (add-ons), `progress`,
    `toast`, `empty`, `skeleton`, `alert-dialog`, `resizable`;
  - `cn`;
  - the tokens in `globals.css`.
- The **`dashboard-01` block** is the base layout: the sidebar, header, KPI
  cards, chart, and data table (see "App shell" above).
- `apps/web/main/src/routes/__root.tsx`: replace the Start `shellComponent` with a
  Router root that hosts the `dashboard-01` shell around `<Outlet/>`, plus an
  `index.html` entry.
- `vite.config.ts`: replace `tanstackStart()` with
  `@tanstack/router-plugin/vite`, and add Tauri dev settings.
- Keep `tsr.config.json`, Prettier/ESLint, and turbo tasks.

## Immediately after approval

1. Create branch `feat/wristband-vdp-design`. Commit `docs/reference/` and this
   document as `docs/superpowers/specs/2026-11-23-wristband-vdp-design.md`.
2. Invoke `superpowers:writing-plans` for **M0 Foundation**.
