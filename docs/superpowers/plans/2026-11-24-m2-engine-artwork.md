# M2 Engine Core & Artwork Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **No test files.** As in M1, the monorepo keeps no `*.test.*` files, test
> crates, `#[cfg(test)]` modules, or test runners (user decision,
> 2026-11-23). Each task is verified with Clippy/rustfmt, typecheck, lint and
> build, by running the app, and with **throwaway check scripts kept in the
> session scratchpad (never committed)** that cover the exact cases listed
> under each task's "Checks".

**Goal:** Render one wristband exactly like the reference samples (artwork,
white panels, QR symbol, QR text, sequential number), import and validate
artwork per wristband, and show a rasterized preview of the real PDF in
KEMXTRI Console.

**Architecture:**

- **`crates/engine` (`kemxtri-engine`).** A pure library with no business
  rules. It bundles the fonts and the ICC profile, inspects PDFs, encodes QR
  symbols, turns text into glyph-outline paths, composes PDFs with
  `pdf-writer`, embeds artwork pages with `hayro-write`, and rasterizes with
  `hayro`.
- **`crates/modules/merge` (`kemxtri-merge`).** Only the standard placement
  presets for now (where the panels go). Nudges and the preview use case
  arrive in M4.
- **`crates/modules/artwork` (`kemxtri-artwork`).** Import, validation, a
  content-addressed asset store, and the `artwork_artworks` table.
- **Composition root.** Artwork commands, a preview workflow (projects +
  artwork + merge + engine), and cascades so that deleting a wristband or
  project removes its artwork row.
- **Frontend.** The wristband page gets steps (Settings · Artwork), and the
  Artwork step imports a PDF (file dialog or drop) and shows the preview.

**Tech Stack:** pdf-writer 0.15, hayro-write 0.7, hayro 0.7.1 / hayro-syntax
0.7, skrifa 0.42, qrcode 0.14.1, miniz_oxide 0.8, sha2 0.10, base64 0.22,
tauri-plugin-dialog 2.8, `@tauri-apps/plugin-dialog` ~2.8.4.

**Spec:** `docs/superpowers/specs/2026-11-23-wristband-vdp-design.md`. The
relevant sections are "Reference specification", "Rust crates",
"Clean-architecture rules", "IPC & frontend", "Verification", and milestone
M2. Task 1 amends the spec with the findings listed under "Decisions from
research" below.

## Decisions from research (2026-11-24)

These were established with scratch prototypes against `docs/reference/`
before this plan was written:

1. **No krilla.** krilla 0.8.2 wraps every embedded PDF page, and every
   transparency group it creates, in an isolated group whose `/CS` is
   hard-coded to RGB (`rgb::color_space(...)` in `pdf.rs` and
   `graphics/xobject.rs`). The reference artwork contains 20% opacity
   elements, so RGB blending would break "transparency blending space is
   CMYK" and "K100 stays single-channel K". The engine instead writes PDFs with
   `pdf-writer` and embeds artwork with `hayro_write::extract`, whose
   group-CS callback lets us set the Japan Color ICC space. A prototype
   produced a page whose panels, QR square and glyphs matched the sample slot
   within 0.0007 mm.
2. **Measured text anchors.** Over all 120 slots per text type, the QR text
   is centered by advance width on panel x = **9.0279** (not 9.0) with its
   baseline at **18.9943** (not 19.0). The sequential number is centered by
   advance width at **9.9650** mm from the panel top, measured along the
   panel, with its cap band centered on panel x = **2.5**. Using the rounded
   spec values would miss the 0.02 mm glyph tolerance (error 0.028 mm).
3. **Font weights pinned.** In Geist v1.9.2, GeistMono-Bold matches the sample
   glyphs (V ink 560 units, I 452, relative side bearings within 0.0001 mm) and
   Geist-Bold matches "PAGE. 1" (P 557 units at 8 pt).
4. **The samples' QR symbol is a placeholder:** a solid K100 square at panel
   (1, 1) of 16 × 16 mm. Real codes must produce a symbol whose module
   bounding box is that same square (Version 1 = 21 modules of 0.7619 mm).
5. **Preview bytes.** `tauri::ipc::Response` does not implement
   `specta::Type`, so the preview PNG travels as a base64 string in a typed
   DTO and is shown with a `data:` URL.
6. **Toolchain.** hayro 0.7 requires Rust **1.92**, so the workspace
   `rust-version` moves from 1.90 to 1.92 (the installed toolchain is 1.100).

## Global Constraints

- **Wristband-local geometry** (mm, upright, origin top-left, 225 × 20):

  | Variant | QR panel 18 × 20 at x | Number panel 5 × 20 at x |
  | --- | --- | --- |
  | Left cut, QR + No. | 25 | 220 |
  | Left cut, QR only | 25 | — |
  | Left cut, No. only | — | 25 |
  | Right cut, QR + No. | 182 | 0 |
  | Right cut, QR only | 182 | — |
  | Right cut, No. only | — | 195 |
  | No add-ons | — | — |

- **Panel contents** (panel-local, y = 0 at the panel top):
  - Panels are white CMYK 0/0/0/0 over the full 20 mm height.
  - The QR symbol is K100 and its modules exactly fill the 16 × 16 square at
    (1, 1). EC level **Q**; the symbol must be **Version 1** (21 modules);
    anything denser is an error.
  - The QR text is GeistMono-Bold **5 pt** K100, centered by advance width on
    x = **9.0279**, baseline y = **18.9943**, at most **15** characters.
  - The number text is GeistMono-Bold **7 pt** K100, rotated 90° CCW (reads
    bottom → top, glyph tops toward −x), centered by advance width along the
    panel at y = **9.9650**, cap band centered on x = **2.5**, at most **11**
    characters.
  - Text is centered for any length (only 15/11-character strings appear in
    the samples).
- **Rotation.** A wristband drawn with `rotate_180` is the upright drawing
  turned 180° about the slot center.
- **PDF structure (every page and Form the engine writes):**
  - One ICCBased CMYK color space from **Japan Color 2001 Coated**, used for
    all fills and also registered as `/DefaultCMYK`.
  - The page `/Group << /S /Transparency /CS <that space> >>`, and the artwork
    XObject group has `/CS <that space>` and `/I true`.
  - An ExtGState `<< /RI /RelativeColorimetric /OP false /op false /OPM 0 >>`
    set at the start of each content stream.
  - No fonts: text is outline paths, one `f` per glyph. Quadratic outline
    segments are converted to cubics.
  - No RGB color space anywhere. Content streams and the ICC stream are
    Flate-compressed.
- **Bundled assets** (in `crates/engine/assets/`, loaded with `include_bytes!`):
  - `GeistMono-Bold.ttf`, sha256
    `8e4dd6ba6c0d420537f400c64cdc130969ab7a4425bb799aa3e07b961dd3062f`.
  - `Geist-Bold.ttf`, sha256
    `1c24df313b8ddc9550e060cfe5321c6374997f2892880af303b5ded45fed2582`.
  - Both fonts come from the Geist v1.9.2 release zip
    (`geist-font/GeistMono/ttf/`, `geist-font/Geist/ttf/`), together with its
    `OFL.txt`.
  - `JapanColor2001Coated.icc` (557,168 bytes), sha256
    `842bd0543ab1ddd8fe1dd154a3752b461a1589eb39b37a28dee764a319d7b333`,
    extracted from `docs/reference/Artwork.pdf` object 17.
- **Artwork rules** (artwork module domain), each with its exact message:
  - Not a readable PDF → "This file is not a readable PDF."
  - Encrypted → "Password-protected PDFs are not supported. Export the
    artwork without a password."
  - Page count other than 1 → "Artwork must be a single-page PDF. This file
    has {n} pages."
  - `/Rotate` other than 0 → "Artwork pages must not be rotated. Export the
    artwork without page rotation."
  - The trim box is page 1's `/TrimBox` intersected with the MediaBox, falling
    back to the CropBox intersected with the MediaBox. It must be 225 × 20
    within ±0.01 mm, otherwise "Artwork must be 225 × 20 mm (trim box). This
    file is {w:.2} × {h:.2} mm."
  - Larger than 50 MB (52,428,800 bytes) → "Artwork files can be at most
    50 MB."
  - The trim box is aligned to the slot and the artwork is clipped to it, so
    bleed is cut off.
- **Dependencies** (workspace `[workspace.dependencies]`, exact spec):
  - Engine: `pdf-writer = "0.15"`, `hayro-write = "0.7"`,
    `hayro = "=0.7.1"`, `hayro-syntax = "0.7"`, `skrifa = "0.42"`,
    `qrcode = { version = "=0.14.1", default-features = false }`,
    `miniz_oxide = "0.8"`.
  - Artwork module: `sha2 = "0.10"`.
  - Composition root: `base64 = "0.22"`, `tauri-plugin-dialog = "2.8"`.
  - Frontend: `@tauri-apps/plugin-dialog` `~2.8.4`.
  - No krilla. `cargo tree -d` must show a single `hayro-syntax`, `skrifa`
    and `pdf-writer`.
- **Toolchain and build:**
  - `rust-version = "1.92"` in `[workspace.package]`.
  - Add `[profile.dev.package."*"] opt-level = 2` so the dev app renders at
    usable speed.
- **Clean architecture** (as M1, checked in review):
  - The engine holds no business rules: placement lives in `merge`, and the
    225 × 20 rule and file limits live in the `artwork` domain.
  - Module `domain/` stays free of `serde`, `specta`, `rusqlite`, `tauri`,
    `std::fs`/`net`/`process`, `kemxtri_engine` and `infrastructure::`.
  - Modules depend only on `kemxtri-kernel`, `kemxtri-engine` (infrastructure
    only) and their own adapters.
- **Frontend:**
  - Tauri APIs (core, dialog, webview events) are imported only under
    `src/lib/ipc/`.
  - Pure helpers use relative imports. UI copy is English.
- **Commits:** Conventional Commits ending with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Artwork with bleed** (MediaBox/CropBox larger than the TrimBox, artwork
   offset).
   - Expected: the trim box lands exactly on the slot and the bleed is
     clipped.
   - _Check:_ Task 2 check 6 (the bleed-wrapped Artwork.pdf renders
     pixel-identical to the original).
2. **Odd files:** a renamed non-PDF, a multi-page PDF, a rotated page, a
   wrong size, or one just over the size limit.
   - Expected: a clear message, nothing stored, and no crash.
   - _Check:_ Task 4 cases and Task 6 UI case 2.
3. **Codes at or beyond the limits:** exactly 15 / 11 characters, 16 / 12
   characters, lowercase or non-alphanumeric QR text, or characters missing
   from the font.
   - Expected: exact limits render; anything else returns an engine error and
     never overflows a panel or yields a denser QR.
   - _Check:_ Task 1 and Task 2 error cases.
4. **A stale preview after settings change.** The operator switches the
   security cut or add-ons, or replaces the artwork.
   - Expected: the preview reflects the new state on the next view.
   - _Check:_ Task 6 UI case 4.
5. **Deleting a wristband or project that has artwork.**
   - Expected: its artwork row is removed, and a later lookup gives "no
     artwork".
   - _Check:_ Task 5 case 7.

### How scratch checks run

- **PDF geometry tool** (Python, stdlib only, in the scratchpad).
  - `pdfmini.py` reads objects (including object streams) and Flate streams.
  - `pdfgeom.py` walks a page's content stream and its Form XObjects, tracking
    `cm`, `q`/`Q`, Form `/Matrix` and `/BBox`, `W n` clips and fill/stroke
    colors. It records every painted path with its bounding box in mm (origin
    top-left of the page, exact cubic extrema) and its clipped visible box.
  - A slot helper maps sample items into wristband-local coordinates. Slot
    origin x is 2.5 (left column) or 227.5 (right column), and y is
    7.565 + 20·row. Rotated slots are mapped with
    `(x, y) → (225 − x, 20 − y)`.
- **Record numbers per sample slot.**
  - Left cut: the right column (upright) holds records 16–30 from top to
    bottom, and the left column (rotated) holds 1–15 from bottom to top.
  - Right cut: the left column (upright) holds 1–15 from top to bottom, and
    the right column (rotated) holds 16–30 from bottom to top.
  - The number text of record *n* is `VVIP-0000nn` (6 digits).
- **Decoding a sample's QR text.**
  - Sort the glyph boxes along the reading direction. Predict each origin as
    `first_origin + i × 1.058333` (5 pt × 600 units).
  - Choose the character from `0123456789ABCDEF-VIP` whose GeistMono-Bold
    glyph box (scaled to 5 pt) differs least from the sample box. Require that
    difference to be < 0.002 mm, otherwise the check fails.
- **Rust checks.** Use a standalone scratch crate (empty `[workspace]`)
  depending by absolute path on `kemxtri-engine`, `kemxtri-merge`,
  `kemxtri-artwork` and `kemxtri-kernel`, plus `rqrr = "0.10"` for QR
  decoding. It ends with `ALL CHECKS PASSED`.
- **UI checks.** Same as M1: `pnpm tauri dev` with
  `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222`, driven
  over CDP. Visit each new page once before scripted runs, because Vite
  reloads the page the first time it optimizes a new dependency.

---

### Task 1: Engine foundation — assets, PDF inspection, text and QR primitives

**Files:**

- Create:
  - `crates/engine/Cargo.toml` (package `kemxtri-engine`);
  - `crates/engine/assets/{GeistMono-Bold.ttf,Geist-Bold.ttf,OFL.txt,JapanColor2001Coated.icc,README.md}`
    (the README records each file's source, version and sha256);
  - `crates/engine/src/{lib.rs,assets.rs,error.rs,inspect.rs,text.rs,qr.rs}`.
- Modify:
  - `Cargo.toml`: add the member, `rust-version = "1.92"`, the new workspace
    dependencies, and `[profile.dev.package."*"] opt-level = 2`;
  - the spec: apply "Decisions from research" 1–5. Update the `engine` row,
    the QR and number panel bullets (9.0279 / 18.9943 / 9.9650 / 2.5, plus the
    placeholder note), the "Font weights" paragraph (pinned) and the IPC
    preview bullet.

**Interfaces:**

- Produces:
  - `assets::{GEIST_MONO_BOLD, GEIST_BOLD, JAPAN_COLOR_2001_COATED}: &'static [u8]`.
  - `error::EngineError` (`thiserror`, `Debug`, `Clone`, `PartialEq`):
    - `UnreadablePdf`, `EncryptedPdf`, `NoPages`;
    - `EmptyText`, `TextTooLong { max: usize, len: usize }`,
      `UnsupportedCharacter(char)`;
    - `QrTooDense { version: i16 }`, `PanelOutOfBounds { x_mm: f64 }`;
    - `Write(String)`, `Raster(String)`.
  - `inspect::PdfFacts { page_count: usize, rotation_deg: u16, trim_width_mm: f64, trim_height_mm: f64 }`
    and `inspect::inspect_pdf(bytes: &[u8]) -> Result<PdfFacts, EngineError>`.
    The trim box follows the Global Constraints rule (`/TrimBox` read from
    `page.raw()` with hayro-syntax's `TRIM_BOX` key). `LoadPdfError::Decryption`
    maps to `EncryptedPdf`; any other load failure maps to `UnreadablePdf`.
  - `text::MonoFont` with:
    - `MonoFont::geist_mono_bold() -> &'static MonoFont` (a `OnceLock` over
      `skrifa::FontRef`);
    - `units_per_em()`, `advance_units()` and `cap_height_units()`, each
      returning `f32` (1000 / 600 / 710);
    - `check(&self, text: &str, max: usize) -> Result<(), EngineError>`
      (non-empty, at most `max` chars, every char mapped);
    - `pub(crate) fn fill_text(&self, content: &mut pdf_writer::Content, text: &str, matrix: [f32; 6]) -> Result<(), EngineError>`.
      `matrix` maps run font units (origin = first glyph origin on the
      baseline) to page points. It emits one `q … cm <outline> f Q` per glyph
      and advances 600 units per char.
  - `qr::QrSymbol::encode(text: &str) -> Result<QrSymbol, EngineError>` (EC Q,
    automatic mode; `QrTooDense` unless Version 1), plus
    `modules(&self) -> usize` and `is_dark(&self, row: usize, col: usize) -> bool`.

- [ ] **Step 1: Copy the assets and record their provenance; amend the spec**

  Take the fonts and `OFL.txt` from the Geist v1.9.2 release
  (`https://github.com/vercel/geist-font/releases/download/v1.9.2/geist-font-v1.9.2.zip`)
  and the ICC from `Artwork.pdf`. Verify all three sha256 values before
  committing.

- [ ] **Step 2: Implement the interfaces above**

- [ ] **Step 3: Verify**

  - Run `pnpm rust:lint` (passes) and `cargo tree -d -p kemxtri-engine`
    (no duplicate `hayro-syntax`, `skrifa` or `pdf-writer`).
  - **Checks** (scratch crate):
    1. `inspect_pdf` on every reference PDF:
       - `Artwork.pdf` gives 1 page, rotation 0, 225.00 × 20.00;
       - `QR Code.pdf` gives 18 × 20;
       - `Sequential Number.pdf` gives 20 × 5;
       - `Template.pdf` and all 8 samples give 455 × 315;
       - every value within 0.001.
    2. Scratch-built PDFs (pdf-writer):
       - 2 pages → `page_count` 2;
       - `/Rotate 90` → `rotation_deg` 90;
       - MediaBox 0 0 231 26 mm with TrimBox 3 3 228 23 mm → 225 × 20;
       - no TrimBox and a CropBox of 225 × 20 inside a larger MediaBox →
         225 × 20;
       - the bytes of `README.md` → `UnreadablePdf`.
    3. `MonoFont`:
       - 1000 / 600 / 710;
       - every char of `0-9A-Z-` maps and has advance 600;
       - the outline bbox of `V` is (20, 0, 580, 710);
       - `check("VVIP-1E7BD98D6C", 15)` passes;
       - 16 chars → `TextTooLong { max: 15, len: 16 }`;
       - `""` → `EmptyText`;
       - `"VVIP-☃"` → `UnsupportedCharacter('☃')`.
    4. `QrSymbol`:
       - `"VVIP-1E7BD98D6C"` → 21 modules;
       - 1,000 random 15-character strings over `0-9A-Z-` → all Version 1;
       - `"vvip-1e7bd98d6c"` → `QrTooDense { version: 2 }` (byte mode);
       - all three finder patterns sit in the corners (dark at (0,0), (0,20),
         (20,0)).
    5. The sha256 values of the three bundled binaries equal the Global
       Constraints values.

- [ ] **Step 4: Commit** — `feat(engine): add bundled assets, PDF inspection, glyph outlines and QR encoding`

---

### Task 2: Engine composition — PDF writer, wristband drawing, rasterizer

**Files:**

- Create `crates/engine/src/{layout.rs,artwork.rs,pdf.rs,wristband.rs,raster.rs}`.
- Modify `crates/engine/src/lib.rs`.

**Interfaces:**

- Consumes: Task 1 (`MonoFont`, `QrSymbol`, `EngineError`, assets).
- Produces:
  - `layout`: `pub const` values (mm as `f64`, sizes in pt as `f64`, limits as
    `usize`) for every number in "Panel contents":
    - `WRISTBAND_WIDTH` 225, `WRISTBAND_HEIGHT` 20;
    - `QR_PANEL_WIDTH` 18, `QR_SYMBOL_OFFSET` 1, `QR_SYMBOL_SIZE` 16;
    - `QR_TEXT_SIZE_PT` 5, `QR_TEXT_CENTER_X` 9.0279,
      `QR_TEXT_BASELINE` 18.9943, `QR_TEXT_MAX` 15;
    - `NUMBER_PANEL_WIDTH` 5, `NUMBER_TEXT_SIZE_PT` 7,
      `NUMBER_TEXT_CENTER_ALONG` 9.9650, `NUMBER_TEXT_CENTER_ACROSS` 2.5,
      `NUMBER_TEXT_MAX` 11.
  - `artwork::ArtworkPdf::from_bytes(bytes: std::sync::Arc<Vec<u8>>) -> Result<ArtworkPdf, EngineError>`.
    It keeps the parsed `hayro_syntax::Pdf`, the page-1 crop origin and the
    trim box (in pt).
  - `wristband::WristbandScene<'a> { artwork: Option<&'a ArtworkPdf>, qr: Option<QrPanel<'a>>, number: Option<NumberPanel<'a>> }`,
    `QrPanel<'a> { x_mm: f64, text: &'a str }` and
    `NumberPanel<'a> { x_mm: f64, text: &'a str }`.
  - `pdf::SlotTransform { x_mm: f64, y_mm: f64, rotate_180: bool }`: the slot's
    top-left on the page.
  - `pdf::DocumentWriter`:
    - `new() -> DocumentWriter` writes the ICC stream, the ICCBased space and
      the ExtGState once.
    - `add_page(&mut self, width_mm: f64, height_mm: f64, draw: impl FnOnce(&mut Canvas<'_>) -> Result<(), EngineError>) -> Result<(), EngineError>`
      writes the page with TrimBox = MediaBox, the CMYK page group, the
      `/DefaultCMYK` and `/CS0` resources, the GS and the used XObjects.
    - `finish(self) -> Vec<u8>`.
    - Artwork XObjects are extracted once per `ArtworkPdf` (keyed by its
      `Arc` pointer) and reused across pages. M5 builds sheets on this.
  - `pdf::Canvas<'_>::draw_wristband(&mut self, scene: &WristbandScene<'_>, slot: SlotTransform) -> Result<(), EngineError>`.
  - `wristband::render_wristband_pdf(scene: &WristbandScene<'_>, rotate_180: bool) -> Result<Vec<u8>, EngineError>`:
    one 225 × 20 mm page.
  - `raster::Rasterizer` trait with
    `fn render_png(&self, pdf: &[u8], page_index: usize, width_px: u32) -> Result<RenderedPng, EngineError>`,
    `RenderedPng { png: Vec<u8>, width_px: u32, height_px: u32 }` (height
    rounded from the page aspect), and the unit struct `HayroRasterizer`
    (white background).

- [ ] **Step 1: Implement `draw_wristband` in this order, all inside the slot
      transform**

  - **Local space.** Draw in wristband-local points, y-up, with the origin at
    the wristband's bottom-left. A local top-left mm point (x, y) is
    `(pt(x), pt(20 − y))`.
  - **Slot transform.** One `cm` maps local space to the page:
    - upright: `[1 0 0 1 pt(x_mm) page_h − pt(y_mm + 20)]`;
    - `rotate_180`: `[−1 0 0 −1 pt(x_mm + 225) page_h − pt(y_mm)]`.
  - **Artwork.** `q`, clip to the 225 × 20 slot rect, then `cm` to translate
    by the slot origin minus (trim − crop). Draw the XObject and `Q`.
  - **QR panel.**
    - Validate the panel: `x_mm` within `0..=207`, otherwise
      `PanelOutOfBounds`. Validate the text with `MonoFont::check` and encode
      it with `QrSymbol`.
    - White rect `f`.
    - All dark modules as one path (one `re` each, module = 16/21 mm) with a
      single `f`.
    - The text: origin x = `x_mm + 9.0279 − len × adv/2`, baseline 18.9943.
  - **Number panel.**
    - Validate the panel: `x_mm` within `0..=220`, otherwise
      `PanelOutOfBounds`; validate the text.
    - White rect `f`.
    - The text with matrix `[0, s, −s, 0, ox, oy]` in local space, where
      `s` = 7/1000 pt per unit, `ox = pt(x_mm + 2.5) + 710·s/2`, and
      `oy = pt(20 − 9.9650) − len × 600·s/2`.
  - **Colors.** `/CS0 cs` then `0 0 0 0 scn` (white) or `0 0 0 1 scn` (K100).

- [ ] **Step 2: Implement `DocumentWriter`, `render_wristband_pdf` and
      `HayroRasterizer`**

  Use `hayro::render` with `x_scale = y_scale = width_px / page_width_pt`
  and `Pixmap::into_png`.

- [ ] **Step 3: Verify**

  - Run `pnpm rust:lint`.
  - **Checks** (scratch crate plus the Python tool):
    1. **Structure** of `render_wristband_pdf` output for the full variant:
       - page `/Group` `/CS` → ICCBased whose stream inflates to the bundled
         ICC (same sha256);
       - `/DefaultCMYK` is that same space, and the XObject `/Group` has the
         same `/CS` and `/I true`;
       - the ExtGState holds exactly `/RI /RelativeColorimetric /OP false /op false /OPM 0`;
       - no `/Font`, `DeviceRGB`, `CalRGB` or `/sRGB`;
       - every fill color in the page stream is `0 0 0 0` or `0 0 0 1` on
         `/CS0`.
    2. **Geometry vs all 8 samples** (both orientations: upright slot row 0
       with `rotate_180 = false`, and rotated slot row 0 with
       `rotate_180 = true`).
       - Inputs: panel x from the Global Constraints table, QR text decoded
         from that sample slot, number text from the slot's record.
       - Expect panels within ±0.005 mm and the QR module bbox equal to the
         sample square ±0.005.
       - Expect every glyph box within ±0.02 mm, and report the worst
         deviation (the prototype reached ≤ 0.0007).
       - The no-add-on variants draw only the artwork.
    3. **Visual diff** at 300 dpi, per variant (upright row 0).
       - Wrap the sample page as an XObject (hayro-write) on a 225 × 20 page
         shifted by −slot origin, so both rasters share one pixel grid.
       - Mask the 16 × 16 symbol square. A pixel differs when any channel
         differs by more than 16.
       - Expect ≤ 0.1% differing pixels.
    4. **QR decode.**
       - Render 200 random `VVIP-` + 10 hex codes and 50 `GA-` + 10 hex
         codes at 600 dpi and decode the QR region with `rqrr`.
       - Every result must equal its text, with version 1.
    5. **Errors:**
       - QR text of 16 chars → `TextTooLong { max: 15, len: 16 }`;
       - number of 12 chars → `TextTooLong { max: 11, len: 12 }`;
       - lowercase QR text → `QrTooDense`;
       - QR panel x 207.01 → `PanelOutOfBounds`;
       - number panel x −0.01 → `PanelOutOfBounds`.
    6. **Bleed.**
       - Scratch-build `bleed.pdf`: a 231 × 26 mm MediaBox/CropBox with
         TrimBox 3 3 228 23, embedding `Artwork.pdf` at (3, 3) mm.
       - The full variant rendered with `bleed.pdf` and with `Artwork.pdf`
         gives identical PNG pixels (≤ 0.01% differing).
    7. **Timing** (release build).
       - `render_wristband_pdf` + `render_png(width 1800)` for the full
         variant takes < 250 ms. Report the numbers.
       - `DocumentWriter` with 30 copies of one artwork embeds exactly one
         artwork XObject.

- [ ] **Step 4: Commit** — `feat(engine): compose wristband PDFs and rasterize previews`

---

### Task 3: `merge` module — standard placement presets

**Files:**

- Create `crates/modules/merge/{Cargo.toml,src/lib.rs,src/domain/{mod.rs,placement.rs}}`
  (package `kemxtri-merge`, depends on `kemxtri-kernel` only).
- Modify `Cargo.toml` (member).

**Interfaces:**

- Produces (`lib.rs` re-exports these from `domain`; the application layer
  for nudges arrives in M4):
  - `MODULE: &str = "merge"`;
  - `migrations() -> &'static [(u32, &'static str)]` (empty for now);
  - `SecurityCut { Left, Right }` and
    `AddOns { qr_code: bool, sequential_number: bool }`;
  - `Placement { qr_panel_x_mm: Option<f64>, number_panel_x_mm: Option<f64> }`;
  - `standard_placement(cut: SecurityCut, add_ons: AddOns) -> Placement`,
    implementing the Global Constraints table.

- [ ] **Step 1: Implement**
- [ ] **Step 2: Verify**
  - Run `pnpm rust:lint`.
  - **Checks:**
    - All 8 combinations equal the table exactly.
    - Each QR x ≤ 207 and each number x ≤ 220, so the engine accepts them.
    - The panels of the QR + No. variants do not overlap.
- [ ] **Step 3: Commit** — `feat(merge): add standard add-on placement presets`

---

### Task 4: `artwork` module — import, validation, asset store

**Files:**

- Create in `crates/modules/artwork/` (package `kemxtri-artwork`):
  - `Cargo.toml`;
  - `src/lib.rs`;
  - `src/domain/{mod.rs,artwork.rs,error.rs}`;
  - `src/application/{mod.rs,dto.rs,error.rs,ports.rs,facade.rs}`;
  - `src/infrastructure/{mod.rs,migrations.rs,sqlite.rs,fs_store.rs,inspector.rs}`.
- Modify `Cargo.toml` (member).

**Interfaces:**

- Consumes: `kemxtri_engine::inspect::{inspect_pdf, PdfFacts}` and
  `EngineError` (infrastructure only), and `kemxtri_kernel::clock::Clock`.
- Produces:
  - `MODULE = "artwork"` and `migrations()`. Version 1 creates
    `artwork_artworks`, `STRICT`, with:
    - `wristband_id TEXT PRIMARY KEY NOT NULL`;
    - `sha256 TEXT NOT NULL CHECK (length(sha256) = 64)`;
    - `file_name TEXT NOT NULL`;
    - `byte_size INTEGER NOT NULL CHECK (byte_size BETWEEN 1 AND 52428800)`;
    - `trim_width_mm REAL NOT NULL` and `trim_height_mm REAL NOT NULL`;
    - `imported_at_ms INTEGER NOT NULL`.
  - **Domain:**
    - `ArtworkRules::check(facts: &ArtworkFacts, byte_size: u64) -> Result<(), DomainError>`
      applies the Global Constraints order: size limit, page count, rotation,
      trim. `ArtworkFacts` is the domain's own copy of the four facts.
    - `FileName::parse(raw)` keeps the base name, 1–255 chars.
  - **Application:**
    - `ArtworkDto { wristband_id: String, file_name: String, byte_size: u32, sha256: String, trim_width_mm: f64, trim_height_mm: f64, imported_at_ms: f64 }`
      (camelCase, `specta::Type`).
    - `ArtworksError { Invalid { field: &'static str, message: String }, Storage(String) }`.
      `field` is always `"file"`, and messages are exactly the Global
      Constraints copy, with the trim size formatted `{:.2}`.
    - Ports:
      - `PdfInspector::inspect(&self, bytes: &[u8]) -> Result<ArtworkFacts, InspectFailure>`,
        where `InspectFailure { Unreadable, Encrypted }`;
      - `AssetStore`: `put(&self, bytes: &[u8]) -> Result<String, String>`
        returns the sha256, and
        `read(&self, sha256: &str) -> Result<Vec<u8>, String>`;
      - `ArtworkRepository` (upsert, get, delete by `wristband_id`).
  - **Facade** `Artworks<'a>::new(conn: &'a rusqlite::Connection, clock: &'a dyn Clock, assets_dir: &'a std::path::Path)`
    with:
    - `import(&self, wristband_id: &str, file_name: &str, bytes: &[u8]) -> Result<ArtworkDto, ArtworksError>`
      validates first, then stores, then upserts: re-import replaces the row.
    - `get(&self, wristband_id: &str) -> Result<Option<ArtworkDto>, ArtworksError>`.
    - `pdf_bytes(&self, wristband_id: &str) -> Result<Option<Vec<u8>>, ArtworksError>`.
    - `remove(&self, wristband_id: &str) -> Result<(), ArtworksError>`, which
      is idempotent.
  - **Infrastructure:**
    - `FsAssetStore` writes `<assets_dir>/<sha256>.pdf` through a temp file and
      rename. An existing file with the same hash is reused.
    - `EngineInspector` wraps `inspect_pdf`.
    - Asset files are never deleted (they are shared by hash; cleanup is M6).

- [ ] **Step 1: Implement the interfaces above**
- [ ] **Step 2: Verify**
  - Run `pnpm rust:lint` and the domain grep from M1 (extended with
    `kemxtri_engine`), which must print nothing.
  - **Checks** (scratch crate, in-memory DB, temp assets dir):
    1. `Artwork.pdf` imports.
       - The DTO has trim 225.00 × 20.00, byte size 381022, and sha256 equal
         to the file's sha256.
       - The asset file exists and `pdf_bytes` returns the same bytes.
    2. Wrong sizes:
       - `QR Code.pdf` → `Invalid { field: "file", message: "Artwork must be 225 × 20 mm (trim box). This file is 18.00 × 20.00 mm." }`;
       - `Template.pdf` → "… 455.00 × 315.00 mm."
    3. Unreadable / multi-page / rotated:
       - `README.md` bytes → "This file is not a readable PDF.";
       - a scratch 2-page PDF → "… This file has 2 pages.";
       - a `/Rotate 90` PDF → the rotation message.
    4. Trim tolerance and size limit:
       - trim 225.009 × 20 accepted; 225.011 × 20 rejected;
       - 52,428,801 bytes rejected with the size message before any parsing
         (time it: < 50 ms).
    5. After any rejection: no row for that wristband and no new asset file.
    6. Replace and dedupe:
       - importing a second valid file replaces the row (one row, new sha);
       - importing the same file for two wristbands stores one asset file.
    7. `remove` twice succeeds; then `get` → `None`.

- [ ] **Step 3: Commit** — `feat(artwork): import and validate wristband artwork`

---

### Task 5: Composition root — artwork commands, preview, cascades, dialog plugin

**Files:**

- Modify in `apps/native/console/src-tauri/`:
  - `Cargo.toml`: add `kemxtri-engine`, `kemxtri-artwork`, `kemxtri-merge`,
    `base64` and `tauri-plugin-dialog`;
  - `capabilities/default.json`: add `"dialog:allow-open"`;
  - `src/lib.rs`: register `tauri_plugin_dialog::init()` **after**
    single-instance;
  - `src/db.rs`: artwork migrations after projects;
  - `src/state.rs`: `assets_dir: PathBuf` = `data_dir/assets`;
  - `src/error.rs`: add `Render { message: String }`, plus
    `From<ArtworksError>` (`Invalid` → `Validation`) and `From<EngineError>`
    (→ `Render`, with the error's display text);
  - `src/ipc.rs` and `src/commands/mod.rs`;
  - `src/commands/projects.rs`: the delete commands call the cascade
    workflow;
  - `apps/native/console/src/lib/ipc/bindings.ts` (regenerated).
- Create `src/commands/{artwork.rs,preview.rs}` and
  `src/workflows/{preview.rs,cascade.rs}`.

**Interfaces:**

- Consumes: Tasks 2–4, plus M1's `with_projects` and the `Projects` facade.
- Produces:
  - Async commands:
    - `import_artwork(wristband_id: String, path: String) -> ArtworkDto`;
    - `get_artwork(wristband_id: String) -> Option<ArtworkDto>`;
    - `remove_artwork(wristband_id: String) -> ()`;
    - `wristband_preview(wristband_id: String, width_px: u32) -> PreviewImage`.
  - `PreviewImage { png_base64: String, width_px: u32, height_px: u32 }`
    (camelCase).
  - `import_artwork` behavior:
    - It checks that the wristband exists (`NotFound` "Wristband not found").
    - If the file is missing it returns `NotFound` "File not found".
    - It checks the size from metadata before reading: more than 50 MB →
      `Validation { field: "file", … }`.
    - The file name is the path's base name.
  - `workflows::preview`:
    - `sample_texts(category: &str) -> (String, String)`. The prefix is the
      category uppercased, filtered to `A-Z0-9`, truncated to 4 chars, and
      `"WB"` if empty. QR = `{prefix}-1E7BD98D6C`; number = `{prefix}-000001`.
      Doc-comment that M3 replaces these with record 1's codes.
    - The workflow reads the wristband and the artwork bytes under the DB lock,
      releases the lock, then builds the scene. Placement comes from
      `standard_placement` mapped from the wristband's cut and add-ons.
    - It renders in `tauri::async_runtime::spawn_blocking`, with `width_px`
      clamped to 400..=4000.
  - `workflows::cascade::{delete_wristband(state, id), delete_project(state, id)}`
    remove the artwork rows of the affected wristbands, then delete through
    `Projects`.

- [ ] **Step 1: Implement**, then run `pnpm tauri dev` once to regenerate the
      bindings.
- [ ] **Step 2: Verify**
  - Run `pnpm rust:lint` and `pnpm typecheck`.
  - **Checks** (CDP `invoke` on the running app, with a seeded project and one
    "VVIP" wristband):
    1. `import_artwork` with `D:\Projects\kemxtri\docs\reference\Artwork.pdf`
       returns trim 225 × 20 and size 381022. `get_artwork` returns the same
       DTO, and `%APPDATA%\KEMXTRI\assets\<sha256>.pdf` exists.
    2. Wrong files:
       - `QR Code.pdf` → `{ kind: "Validation", field: "file", message: "Artwork must be 225 × 20 mm (trim box). This file is 18.00 × 20.00 mm." }`;
       - a missing path → `{ kind: "NotFound", message: "File not found" }`.
    3. `wristband_preview(id, 1800)` returns 1800 × 160 and valid PNG
       base64 (it starts with `iVBORw0KGgo`).
    4. Decode the preview PNG for two settings and sample two points:
       - Right / QR only: the pixel at mm (182.5, 10) is near-white and the
         pixel at mm (25.5, 10) is not.
       - Left / QR only: the reverse.
       - These points lie in the 1 mm white margin between the panel edge and
         the symbol.
    5. `remove_artwork`, then the preview still renders (panels on white);
       `get_artwork` → `null`.
    6. `wristband_preview` for an unknown id → `NotFound`. Report the
       end-to-end time of five previews in the dev build.
    7. Cascades:
       - Import, then delete the wristband: `get_artwork(old id)` → `null`.
       - Import for a wristband in a second project, delete that project:
         `get_artwork` → `null`.
    8. The second-instance behavior from M1 still holds: one process.
- [ ] **Step 3: Commit** — `feat(console): add artwork commands and wristband preview`

---

### Task 6: Frontend — wristband steps and the Artwork page

**Files:**

- Move `src/routes/projects/$projectId/wristbands/$wristbandId.tsx` into:
  - `.../$wristbandId/route.tsx`: the loader, crumb and not-found handling
    from M1, a header (name + status) and `WristbandSteps` above `<Outlet/>`;
  - `.../$wristbandId/index.tsx`: the M1 settings form and delete action.
- Create:
  - `.../$wristbandId/artwork.tsx` (crumb `"Artwork"`);
  - `src/features/projects/wristband-steps.tsx`;
  - `src/features/artwork/{queries.ts,artwork-step.tsx,artwork-dropzone.tsx,wristband-preview.tsx,file-size.ts}`;
  - `src/lib/ipc/files.ts`.
- Modify:
  - `src/lib/ipc/errors.ts`: add `"Render"` to the known kinds;
  - `apps/native/console/package.json`: `@tauri-apps/plugin-dialog` `~2.8.4`.

**Interfaces:**

- Consumes: Task 5 commands and types; M1 queries and `fieldError` /
  `commandErrorMessage`.
- Produces:
  - `files.ts`:
    - `pickPdf(): Promise<string | null>` (dialog `open`, single file, filter
      `PDF` / `pdf`);
    - `onPdfDrop(h: { onHover: (over: boolean) => void; onDrop: (path: string) => void }): Promise<() => void>`,
      using `getCurrentWebview().onDragDropEvent`. It ignores drops that are
      not a single `.pdf` (case-insensitive) and returns the unlisten
      function.
  - `formatFileSize(bytes: number): string`:
    - under 1024 → `"{n} B"`;
    - under 1 MiB → `"{x.x} KB"` (one decimal);
    - otherwise `"{x.x} MB"`.
  - `queries.ts`:
    - `artworkQuery(wristbandId)` with key `["artwork", id]`;
    - `previewQuery(wristbandId, widthPx, revision)` with key
      `["preview", id, widthPx, revision]` and `staleTime: Infinity`;
    - `useImportArtwork()` and `useRemoveArtwork()`, which invalidate
      `["artwork", id]` and `["preview", id]`.
  - `WristbandSteps`: tabs **Settings** (`/…/$wristbandId`) and **Artwork**
    (`/…/$wristbandId/artwork`). Each `TabsTrigger` renders a router `Link`,
    and the active tab follows the pathname.
  - The Artwork step (`artwork-step.tsx`):
    - **No artwork:** an `ArtworkDropzone` card with "Drop the artwork PDF
      here", a "Choose file" button and the rule line "One page · 225 × 20 mm
      trim box · up to 50 MB". It highlights while a file hovers.
    - **Importing:** the buttons are disabled and a spinner shows.
    - **Import error:** a destructive `Alert` with `commandErrorMessage(e)`.
    - **Artwork present:**
      - `WristbandPreview` with the image, alt "Preview of {wristband
        name}", and the caption "Sample codes. Real codes come from the Data
        step.";
      - the details: file name, `formatFileSize`, trim `"225.00 × 20.00 mm"`,
        and the imported date in `en-GB`;
      - **Replace** (`pickPdf`) and **Remove** (`AlertDialog`: "Remove the
        artwork from “{name}”?"). Dropping a file replaces the artwork.
  - Preview details:
    - `revision` is `` `${wristband.updatedAtMs}-${artwork?.sha256 ?? "none"}` ``.
    - `widthPx` is the container width × `devicePixelRatio`, rounded up to a
      multiple of 200 and clamped to 400–4000, measured with a
      `ResizeObserver`.
    - A `Skeleton` of the same aspect (225 : 20) shows while loading.

- [ ] **Step 1: Implement**, then run `pnpm install` and
      `pnpm --filter console generate-routes`.
- [ ] **Step 2: Verify**
  - Run `pnpm typecheck && pnpm lint && pnpm --filter console build`.
  - **Checks:**
    - Scratch `.mjs`: `formatFileSize` gives 0 → `"0 B"`, 1023 → `"1023 B"`,
      381022 → `"372.1 KB"`, 52428800 → `"50.0 MB"`.
    - CDP (patch `window.__TAURI_INTERNALS__.invoke` so that `plugin:dialog|open`
      returns a chosen path and every other command passes through):
      1. The wristband page shows the Settings and Artwork tabs, the crumb
         reads "Projects › {project} › {wristband} › Artwork", and the empty
         dropzone is visible.
      2. Choose file → `QR Code.pdf` shows the alert with the exact 18.00 ×
         20.00 message, and no artwork is stored.
      3. Choose file → `Artwork.pdf` shows the preview `img` (`naturalWidth`
         ≥ 400) and the details "Artwork.pdf", "372.1 KB" and
         "225.00 × 20.00 mm".
      4. On Settings, switch the security cut to Right and save, then return
         to Artwork.
         - The preview `src` has changed.
         - Draw the image to a canvas: the pixel at mm (182.5, 10) is
           near-white and the one at mm (25.5, 10) is not.
      5. Remove → confirm → the empty dropzone returns.
      6. Emit `tauri://drag-drop` with `{ paths: [Artwork.pdf], position: {x: 0, y: 0} }`
         through `plugin:event|emit`; the artwork imports. If the emit does
         not reach the webview listener, report this case as manually
         unverified.
      7. Take a screenshot of the Artwork step with the preview.
- [ ] **Step 3: Commit** — `feat(console): add the wristband artwork step with live preview`

---

### Task 7: Docs and the M2 gate

**Files:**

- Modify:
  - `README.md`: prerequisites Rust ≥ 1.92; the structure gains
    `crates/engine` (with `assets/` provenance), `crates/modules/artwork` and
    `crates/modules/merge`; the asset folder `%APPDATA%\KEMXTRI\assets`;
  - the memory file `kemxtri-project-status.md`: M2 done (outside the repo).

- [ ] **Step 1: Update the docs**
- [ ] **Step 2: Run the full gate**
  - Run `pnpm format && pnpm rust:lint && pnpm turbo run typecheck lint build --force`;
    a second `pnpm format` changes nothing.
  - `git ls-files | grep -iE "\.test\.|/tests/|vitest"` and
    `grep -rn "cfg(test)" crates apps` print nothing.
  - `cargo tree -d` shows no duplicate `hayro-syntax`, `skrifa` or
    `pdf-writer`.
- [ ] **Step 3: Re-run the precision checks on the final tree**
  - Task 2 checks 1–4 and 6 (structure, 8-variant geometry, visual diff, QR
    decode, bleed).
  - Report the worst glyph deviation, the worst panel deviation, the
    differing-pixel percentage per variant, and the decode count (250/250).
- [ ] **Step 4: Commit** — `docs: document M2 engine and artwork`
