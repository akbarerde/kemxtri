# R2 Artwork Formats and Added Rows Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Artwork can be a PNG, JPG or PDF of at most 5 MB, and imported data can grow from a second file without changing existing rows.

**Architecture:** The engine gains an `Artwork` enum (PDF page or image) and embeds images as image XObjects (JPEG passed through as DCT, PNG decoded and Flate-compressed with an alpha soft mask). The artwork module inspects either kind, applies the size, trim and proportion rules, and stores `<sha256>.<ext>` (schema v2 adds the kind and pixel size). The dataset module gains `append` and `check_append`; the composition root grows the quantity in the same transaction. The import dialog offers Add after row N or Replace.

**Tech Stack:** Rust (pdf-writer, hayro, `png`, miniz_oxide, rusqlite), Tauri 2 + tauri-specta, React + TanStack Query.

**Spec:** `docs/superpowers/specs/2026-11-24-flow-redesign-design.md` (Artwork tab, Data tab "Add rows")

## Global Constraints

- No test files or test tooling; verify with scratch crates/scripts in the session scratchpad and CDP checks (user rule). Never touch the user's project "KEMXTRI Fest 2026".
- UI copy and docs in English; "KEMXTRI" in caps.
- Artwork: PDF, PNG or JPG; at most 5 MB (5,242,880 bytes) for every kind.
  - PDF: one page, not rotated. Exact = trim box 225 × 20 mm ± 0.01.
  - Images: exact = |width/height − 11.25| / 11.25 ≤ 1% (stretched to 225 × 20 mm). Images keep their color space (gray, RGB or CMYK JPEG; Adobe-inverted CMYK JPEGs get `Decode [1 0 1 0 1 0 1 0]`).
  - Auto-fit (user decision): a non-exact artwork is accepted with a fit chosen at import — **Fill** (scale s = max(225/w, 20/h), centred, overflow clipped) or **Fit** (s = min(...), centred, white paper around); changeable on the Artwork tab unless locked. Exact artwork has fit "exact".
  - dpi = image px ÷ placed inches (the placed size after the fit); below 300 dpi is a warning.
- Messages (exact):
  - "Artwork files can be at most 5 MB."
  - "Choose a PDF, PNG or JPG file."
  - "This image can't be read."
  - "Choose Fill or Fit: this artwork is not 225 × 20 mm." (import of a non-exact file without a fit)
  - Fill: "Filled: {a} mm cut from the left and right." / "…from the top and bottom." Fit: "Fitted: {a} mm of white at the left and right." / "…at the top and bottom." ({a} per side, one decimal)
  - Warning: "At 225 mm wide this image prints at {dpi} dpi. 300 dpi or more prints sharp."
  - "Rows can be added only to imported data. Raise the quantity to add created rows."
  - "This file has {n} columns; the data has {m}."
  - "The file's columns don't match the data ({names})."
  - "The data can have at most 100,000 rows."
  - Warning: "{d} of these rows are already in the data."
- Adding rows is allowed while locked; existing rows never change; the quantity grows by the added count in the same transaction.
- Gate after each task: `pnpm format`, `pnpm turbo run typecheck lint build --force`, `pnpm rust:lint`. Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`; never push.

## Review Focus

1. A CMYK JPEG from Photoshop (Adobe APP14) must not print inverted.
2. A PNG with transparency must show the background as white paper, not black.
3. A 16-bit or palette PNG must embed correctly.
4. Adding rows twice from the same file is warned, and existing rows (and their UIDs) stay identical.
5. An artwork over 5 MB is refused before the file is read into memory.

---

### Task 1: Engine image artwork

**Files:** `crates/engine/src/{artwork.rs,pdf.rs,wristband.rs,inspect.rs,lib.rs}`, `crates/engine/Cargo.toml` (+ `png`), workspace `Cargo.toml`.

**Interfaces — Produces:**
- `pub enum Artwork { Pdf(ArtworkPdf), Image(ArtworkImage) }`, `Artwork::from_bytes(Arc<Vec<u8>>) -> Result<Artwork, EngineError>` (sniffs `%PDF`, PNG signature, JPEG `FF D8`).
- `pub struct ImageFacts { pub kind: ImageKind, pub width_px: u32, pub height_px: u32 }`, `pub enum ImageKind { Png, Jpeg }`, `pub fn inspect_image(bytes: &[u8]) -> Result<ImageFacts, EngineError>`.
- `pub enum ArtworkFit { Exact, Fill, Fit }`; `pub struct PlacedArtwork<'a> { pub artwork: &'a Artwork, pub fit: ArtworkFit }`; `WristbandScene.artwork: Option<PlacedArtwork<'a>>`; drawn clipped to 225 × 20 mm, embedded once per document.

- [ ] Step 1: implement (JPEG header parse for size/components/Adobe; PNG via `png` with `EXPAND | STRIP_16`, alpha → `SMask`; gray/RGB/CMYK color spaces).
- [ ] Step 2: scratch crate `r2t1`: PNG (RGB, RGBA, palette, 16-bit), gray JPEG, RGB JPEG, Adobe CMYK JPEG → `render_wristband_pdf` → `HayroRasterizer` PNG; check pixel colors at known spots (white where transparent, colors not inverted); Fill/Fit of a square image and of an A4 PDF put the expected colors at the edges and centre; the PDF has one image XObject per artwork. Expected `ALL CHECKS PASSED`; `cargo clippy -p kemxtri-engine -- -D warnings`.
- [ ] Step 3: commit `feat(engine): PNG and JPEG artwork`.

### Task 2: Artwork module formats

**Files:** `crates/modules/artwork/src/**` (rules, errors, inspector, store `<sha256>.<ext>`, schema v2: `kind TEXT NOT NULL DEFAULT 'pdf' CHECK (kind IN ('pdf','png','jpeg'))`, `width_px INTEGER`, `height_px INTEGER`, byte_size CHECK widened to keep old rows).

**Interfaces — Produces:** `ArtworkFitDto = "exact" | "fill" | "fit"`; `ArtworkFileDto { kind, widthMm: Option, heightMm: Option, widthPx: Option, heightPx: Option, exact: bool }` from `Artworks::inspect(file_name, bytes)`; `Artworks::import(w, file_name, bytes, fit: Option<ArtworkFitDto>)`; `Artworks::set_fit(w, fit)`; `ArtworkDto` + `kind`, `fit`, `widthPx`, `heightPx` (trim fields hold the PDF's natural size); `Artworks::bytes(w) -> Option<(ArtworkKindDto, ArtworkFitDto, Vec<u8>)>` (replaces `pdf_bytes`). Schema v2 also adds `fit TEXT NOT NULL DEFAULT 'exact'`.

- [ ] Step 1: implement; existing `.pdf` assets keep working.
- [ ] Step 2: scratch `r2t2`: v1 → v2 keeps a stored PDF artwork (fit exact); 5 MB + 1 refused; PNG 2657 × 236 exact; 2657 × 300 not exact → import without fit refused, with Fill ok; A4 PDF not exact, Fit ok; set_fit; GIF refused ("Choose a PDF, PNG or JPG file."). `cargo clippy -p kemxtri-artwork -- -D warnings`.
- [ ] Step 3: commit `feat(artwork): PNG and JPG artwork up to 5 MB`.

### Task 3: Artwork in the app

**Files:** `src-tauri/src/{commands/artwork.rs,workflows/preview.rs}`, `src/features/artwork/*`, `src/lib/ipc/files.ts`.

- [ ] Step 1: commands `inspect_artwork_file(path)`, `import_artwork(wristbandId, path, fit)`, `set_artwork_fit(wristbandId, fit)` (locked guard); size check before reading uses 5 MB; preview uses the placed artwork; picker filter "Artwork (PDF, PNG, JPG)"; drop accepts pdf/png/jpg/jpeg; dropzone copy "PDF, PNG or JPG, up to 5 MB"; a non-exact file opens a "Place the artwork" dialog (Fill / Fit, each with a to-scale sketch and the cut/white amount); the Artwork tab shows a Fill/Fit toggle for non-exact artwork, Type, size, dpi, and the dpi warning.
- [ ] Step 2: CDP: import exact PNG, JPG and PDF through the stubbed dialog (preview renders, zone shaded, details); a square PNG and an A4 PDF open the placement dialog (Fill/Fit amounts), switching fit on the tab re-renders; low-dpi warning; > 5 MB message; light/dark.
- [ ] Step 3: commit `feat(console): PNG and JPG artwork`.

### Task 4: Add rows from a file

**Files:** `crates/modules/dataset/src/{application/facade.rs,application/dto.rs,lib.rs}`, `src-tauri/src/{commands/dataset.rs,workflows/dataset.rs,ipc.rs}`, `src/features/dataset/{import-data-dialog.tsx,data-table-view.tsx,data-step.tsx,queries.ts}`.

**Interfaces — Produces:** `AppendCheckDto { row_count: u32, duplicate_count: u32 }`; `Datasets::check_append(w, header: Option<&[String]>, rows: &[Vec<String>]) -> AppendCheckDto`; `Datasets::append(w, header, rows) -> u32` (allowed while locked); commands `check_data_append(wristbandId, path, hasHeader)`, `append_data_file(wristbandId, path, hasHeader) -> DataDto`.

- [ ] Step 1: implement; the import dialog gets a mode toggle "Add after row N" / "Replace" (Add default for imported data; Replace hidden when locked; created data: Replace only); toolbar "Add rows" (imported data, also when locked) opens the picker in Add mode; a drop on imported data opens the dialog in Add mode.
- [ ] Step 2: scratch `r2t4` (facade: append 2,000 + 500, row 1–2,000 unchanged, duplicates counted, column count/name mismatch messages, 100,000 limit, locked append ok, created data refused) and CDP (dialog modes, warning, quantity grows, locked add).
- [ ] Step 3: commit `feat: add rows to imported data from a file`.

### Task 5: Acceptance and merge

- [ ] README (artwork formats, asset names), full gate, final review, fast-forward `master`, delete the branch, restart the dev app normally, update memory.
