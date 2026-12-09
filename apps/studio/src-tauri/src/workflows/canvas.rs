//! Canvas use cases that span modules: the layout (merge), the wristband's
//! security cut (projects), its lock and row values (dataset), its artwork
//! (artwork) and the engine.

use kemxtri_artwork::Artworks;
use kemxtri_dataset::{ColumnDto, Datasets, DatasetsError, Locked};
use kemxtri_engine::EngineError;
use kemxtri_engine::artwork::PlacedArtwork;
use kemxtri_engine::element::{Element, ElementContent, TextFit, element_shape};
use kemxtri_engine::qr::QrSymbol;
use kemxtri_engine::text::{Font, FontFace};
use kemxtri_engine::wristband::{WristbandScene, render_wristband_pdf};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_merge::{
    CutDto, ElementDto, FontDto, LayoutDto, Layouts, MIN_QR_MODULE_MM, engine_element,
};
use kemxtri_projects::{Projects, SecurityCutDto};
use serde::{Deserialize, Serialize};

use crate::error::{CommandError, MessageDto};
use crate::state::AppState;
use crate::workflows::preview::{PreviewImage, clamp_width, load_artwork, png_image};
use crate::workflows::status;

/// Rows read per query when checking every row.
const PAGE: u32 = 1000;
/// Row numbers listed per preflight issue.
const LISTED_ROWS: usize = 5;
/// One step of the canvas editor's fitted box width (0.0001 mm).
const TEXT_WIDTH_TOLERANCE_MM: f64 = 1e-4;

/// A QR panel, a rotated sequential number or centred static text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PresetDto {
    QrPanel,
    NumberPanel,
    StaticText,
}

/// An element's outline for the editor.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ElementShapeDto {
    /// SVG path data in element-local mm (y down); empty when the value
    /// can't be drawn.
    pub path: String,
    /// Automatic background [x, y, width, height] around this row's outline.
    pub content_panel_mm: Option<[f64; 4]>,
    pub text_width_mm: Option<f64>,
    pub qr_module_mm: Option<f64>,
    /// What is wrong with the value, as a sentence.
    pub problem: Option<MessageDto>,
}

/// A row or sheet rendered with its canvas elements.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct RecordPreviewDto {
    pub image: PreviewImage,
    /// "Element {n}: {problem}"; elements that can't be drawn are left out.
    pub problems: Vec<MessageDto>,
}

/// What a preflight issue is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum PreflightKindDto {
    MissingColumn,
    Empty,
    UnsupportedCharacter,
    TooWide,
    QrTooDense,
}

const KINDS: [PreflightKindDto; 5] = [
    PreflightKindDto::MissingColumn,
    PreflightKindDto::Empty,
    PreflightKindDto::UnsupportedCharacter,
    PreflightKindDto::TooWide,
    PreflightKindDto::QrTooDense,
];

/// Rows of one element with one kind of problem.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PreflightIssueDto {
    /// The element's number, from 1.
    pub element: u32,
    pub kind: PreflightKindDto,
    pub column: String,
    /// Rows affected (every row for a missing column).
    pub count: u32,
    /// The first affected row numbers (none for a missing column).
    pub rows: Vec<u32>,
}

pub fn layout(state: &AppState, id: &str) -> Result<LayoutDto, CommandError> {
    let conn = state.lock_db()?;
    Projects::new(&conn, &SystemClock).get_wristband(id)?;
    Ok(Layouts::new(&conn, &SystemClock).get(id)?)
}

/// Saves the layout and the status it leads to; refused while locked.
pub fn save(
    state: &AppState,
    id: &str,
    elements: Vec<ElementDto>,
) -> Result<LayoutDto, CommandError> {
    let conn = state.lock_db()?;
    Projects::new(&conn, &SystemClock).get_wristband(id)?;
    if Datasets::new(&conn, &SystemClock).is_locked(id)? {
        return Err(DatasetsError::Locked {
            what: Locked::Canvas,
        }
        .into());
    }
    let tx = conn.unchecked_transaction()?;
    let layout = Layouts::new(&conn, &SystemClock).save(id, elements)?;
    super::codes::note_entered(&conn, id)?;
    status::sync(&conn, &state.assets_dir, id)?;
    tx.commit()?;
    Ok(layout)
}

/// A preset's elements for the wristband's current security cut.
pub fn presets(
    state: &AppState,
    id: &str,
    preset: PresetDto,
    column: &str,
    with_qr: bool,
) -> Result<Vec<ElementDto>, CommandError> {
    let conn = state.lock_db()?;
    let wristband = Projects::new(&conn, &SystemClock).get_wristband(id)?;
    let cut = match wristband.security_cut {
        SecurityCutDto::Left => CutDto::Left,
        SecurityCutDto::Right => CutDto::Right,
    };
    let layouts = Layouts::new(&conn, &SystemClock);
    if matches!(preset, PresetDto::QrPanel) {
        return Ok(layouts.qr_panel_preset(cut, column));
    }
    let datasets = Datasets::new(&conn, &SystemClock);
    let row = datasets.row_one(id)?;
    let index = column_index(&datasets.data(id)?.columns, column);
    let value = index
        .and_then(|i| row.as_ref()?.cells.get(i))
        .map_or("", String::as_str);
    let value: String = value.chars().take(MAX_VALUE_CHARS).collect();
    let value = value.as_str();
    let text = if matches!(preset, PresetDto::NumberPanel) {
        layouts.number_panel_preset(cut, with_qr, column, value)
    } else {
        layouts.static_text_preset(column, value)
    };
    Ok(vec![text])
}

/// The problem with a value the engine refused.
fn problem(error: &EngineError) -> Message {
    match error {
        EngineError::EmptyText => Message::new("error.canvas.emptyValue"),
        EngineError::UnsupportedCharacter(c) => {
            Message::new("error.canvas.fontCharacter").with("char", *c)
        }
        EngineError::QrTooDense { .. } => Message::new("error.canvas.qrTooSmall"),
        other => other.message(),
    }
}

/// What is wrong with a value that does draw: text wider than its box, or
/// QR modules under the minimum.
fn soft_problem(
    element: &Element<'_>,
    text_width: Option<f64>,
    module: Option<f64>,
) -> Option<Message> {
    let limit = match element.content {
        ElementContent::Qr {
            caption: Some(caption),
            ..
        } => caption.width_mm,
        ElementContent::Text {
            fit: TextFit::Content { .. },
            ..
        } => f64::INFINITY,
        _ => element.width_mm,
    };
    if text_width.is_some_and(|w| w > limit + TEXT_WIDTH_TOLERANCE_MM) {
        return Some(Message::new("error.canvas.tooWide"));
    }
    if module.is_some_and(|m| m < MIN_QR_MODULE_MM) {
        return Some(Message::new("error.canvas.qrTooSmall"));
    }
    None
}

/// The most characters of one value outlined or measured per element.
const MAX_VALUE_CHARS: usize = 10_000;

/// Each element's outline for its value (`""` when `values` is short).
pub fn shapes(elements: &[ElementDto], values: &[String]) -> Vec<ElementShapeDto> {
    elements
        .iter()
        .enumerate()
        .map(|(i, dto)| {
            let value = values.get(i).map_or("", String::as_str);
            if i >= 20 {
                return ElementShapeDto {
                    path: String::new(),
                    content_panel_mm: None,
                    text_width_mm: None,
                    qr_module_mm: None,
                    problem: Some(MessageDto::from(
                        Message::new("error.canvas.maxElements").with("max", 20),
                    )),
                };
            }
            if value.chars().count() > MAX_VALUE_CHARS {
                return ElementShapeDto {
                    path: String::new(),
                    content_panel_mm: None,
                    text_width_mm: None,
                    qr_module_mm: None,
                    problem: Some(MessageDto::from(
                        Message::new("error.canvas.valueTooLong").with("n", i + 1),
                    )),
                };
            }
            let element = engine_element(dto, value);
            match element_shape(&element) {
                Ok(shape) => ElementShapeDto {
                    path: shape.svg_path(),
                    content_panel_mm: shape.content_panel_mm,
                    text_width_mm: shape.text_width_mm,
                    qr_module_mm: shape.qr_module_mm,
                    problem: soft_problem(&element, shape.text_width_mm, shape.qr_module_mm)
                        .map(MessageDto::from),
                },
                Err(error) => ElementShapeDto {
                    path: String::new(),
                    content_panel_mm: None,
                    text_width_mm: None,
                    qr_module_mm: None,
                    problem: Some(problem(&error).into()),
                },
            }
        })
        .collect()
}

/// Where `name` is among the data's columns, ignoring case.
pub(crate) fn column_index(columns: &[ColumnDto], name: &str) -> Option<usize> {
    let name = name.trim().to_lowercase();
    columns.iter().position(|c| c.name.to_lowercase() == name)
}

/// Each element's value in a row's `cells`; `None` when its column is not
/// in the data.
pub(crate) fn row_values(
    elements: &[ElementDto],
    columns: &[ColumnDto],
    cells: &[String],
) -> Vec<Option<String>> {
    elements
        .iter()
        .map(|dto| {
            column_index(columns, &dto.column).map(|i| cells.get(i).cloned().unwrap_or_default())
        })
        .collect()
}

/// The engine elements that can be drawn with `values`, and
/// "Element {n}: {problem}" for each one left out or drawn with a problem.
pub(crate) fn drawable<'a>(
    elements: &[ElementDto],
    values: &'a [Option<String>],
) -> (Vec<Element<'a>>, Vec<Message>) {
    let mut drawn = Vec::new();
    let mut problems = Vec::new();
    for (i, (dto, value)) in elements.iter().zip(values).enumerate() {
        let n = i + 1;
        let Some(value) = value else {
            problems.push(
                Message::new("error.canvas.columnMissing")
                    .with("n", n)
                    .with("column", dto.column.as_str()),
            );
            continue;
        };
        if value.chars().count() > MAX_VALUE_CHARS {
            problems.push(element_problem(
                n,
                Message::new("error.canvas.valueTooLong").with("n", n),
            ));
            continue;
        }
        let element = engine_element(dto, value);
        match element_shape(&element) {
            Ok(shape) => {
                if let Some(p) = soft_problem(&element, shape.text_width_mm, shape.qr_module_mm) {
                    problems.push(element_problem(n, p));
                }
                drawn.push(element);
            }
            Err(error) => problems.push(element_problem(n, problem(&error))),
        }
    }
    (drawn, problems)
}

/// "Element {n}: {problem}".
fn element_problem(n: usize, problem: Message) -> Message {
    Message::new("error.canvas.element")
        .with("n", n)
        .with("problem", problem)
}

/// Renders row `row_no` with the supplied layout. Elements whose value can't
/// be drawn are left out and named in `problems`.
pub async fn record_preview(
    state: &AppState,
    id: &str,
    row_no: u32,
    width_px: u32,
    elements: Vec<ElementDto>,
) -> Result<RecordPreviewDto, CommandError> {
    Layouts::validate(&elements)?;
    let (artwork, columns, cells) = {
        let conn = state.lock_db()?;
        Projects::new(&conn, &SystemClock).get_wristband(id)?;
        let datasets = Datasets::new(&conn, &SystemClock);
        let data = datasets.data(id)?;
        if row_no == 0 || row_no > data.row_count {
            return Err(CommandError::not_found(
                Message::new("error.canvas.rowMissing").with("row", row_no),
            ));
        }
        let cells = datasets
            .rows(id, row_no - 1, 1)?
            .rows
            .into_iter()
            .next()
            .map(|row| row.cells)
            .unwrap_or_default();
        (
            Artworks::new(&conn, &SystemClock, &state.assets_dir).bytes(id)?,
            data.columns,
            cells,
        )
    };
    let width = clamp_width(width_px);
    tauri::async_runtime::spawn_blocking(move || {
        let artwork = load_artwork(artwork)?;
        let values = row_values(&elements, &columns, &cells);
        let (drawn, problems) = drawable(&elements, &values);
        let scene = WristbandScene {
            artwork: artwork
                .as_ref()
                .map(|(artwork, fit)| PlacedArtwork { artwork, fit: *fit }),
            elements: &drawn,
        };
        let image = png_image(&render_wristband_pdf(&scene, false)?, width)?;
        Ok(RecordPreviewDto {
            image,
            problems: problems.into_iter().map(MessageDto::from).collect(),
        })
    })
    .await
    .map_err(|e| CommandError::failed("error.canvas.previewFailed", e))?
}

/// Every row's cells, a page at a time.
fn all_rows(
    datasets: &Datasets<'_>,
    id: &str,
    row_count: u32,
) -> Result<Vec<Vec<String>>, CommandError> {
    let mut rows = Vec::with_capacity(row_count as usize);
    let mut offset = 0;
    while offset < row_count {
        rows.extend(
            datasets
                .rows(id, offset, PAGE)?
                .rows
                .into_iter()
                .map(|r| r.cells),
        );
        offset += PAGE;
    }
    Ok(rows)
}

/// Checks every row against the supplied layout.
pub async fn check(
    state: &AppState,
    id: &str,
    elements: Vec<ElementDto>,
) -> Result<Vec<PreflightIssueDto>, CommandError> {
    Layouts::validate(&elements)?;
    let (columns, rows) = {
        let conn = state.lock_db()?;
        Projects::new(&conn, &SystemClock).get_wristband(id)?;
        let datasets = Datasets::new(&conn, &SystemClock);
        let data = datasets.data(id)?;
        (data.columns, all_rows(&datasets, id, data.row_count)?)
    };
    tauri::async_runtime::spawn_blocking(move || preflight(&elements, &columns, &rows))
        .await
        .map_err(|e| CommandError::failed("error.canvas.checkFailed", e))
}

/// One element's problems over `rows`, by kind.
#[derive(Default)]
struct Tally {
    count: u32,
    rows: Vec<u32>,
}

pub(crate) fn preflight(
    elements: &[ElementDto],
    columns: &[ColumnDto],
    rows: &[Vec<String>],
) -> Vec<PreflightIssueDto> {
    let mut issues = Vec::new();
    for (i, dto) in elements.iter().enumerate() {
        let n = i as u32 + 1;
        let Some(index) = column_index(columns, &dto.column) else {
            issues.push(PreflightIssueDto {
                element: n,
                kind: PreflightKindDto::MissingColumn,
                column: dto.column.clone(),
                count: rows.len() as u32,
                rows: Vec::new(),
            });
            continue;
        };
        let mut tallies: [Tally; 5] = Default::default();
        for (r, cells) in rows.iter().enumerate() {
            let value = cells.get(index).map_or("", String::as_str);
            if let Some(kind) = row_problem(dto, value) {
                let tally = &mut tallies[KINDS.iter().position(|k| *k == kind).unwrap_or(0)];
                tally.count += 1;
                if tally.rows.len() < LISTED_ROWS {
                    tally.rows.push(r as u32 + 1);
                }
            }
        }
        for (kind, tally) in KINDS.iter().zip(tallies) {
            if tally.count > 0 {
                issues.push(PreflightIssueDto {
                    element: n,
                    kind: *kind,
                    column: dto.column.clone(),
                    count: tally.count,
                    rows: tally.rows,
                });
            }
        }
    }
    issues
}

/// The problem one value has in one element, if any.
fn row_problem(dto: &ElementDto, value: &str) -> Option<PreflightKindDto> {
    if value.is_empty() {
        return Some(PreflightKindDto::Empty);
    }
    match engine_element(dto, value).content {
        ElementContent::Text {
            font, size_pt, fit, ..
        } => {
            let limit = if fit == TextFit::Advance {
                dto.width_mm
            } else {
                f64::INFINITY
            };
            text_problem(value, font, size_pt, limit)
        }
        // The version alone: building every symbol would take minutes.
        ElementContent::Qr { caption, .. } => match QrSymbol::modules_for(value) {
            Ok(modules) if dto.width_mm / (modules as f64) < MIN_QR_MODULE_MM => {
                Some(PreflightKindDto::QrTooDense)
            }
            Ok(_) => caption.and_then(|c| text_problem(value, c.font, c.size_pt, c.width_mm)),
            Err(_) => Some(PreflightKindDto::QrTooDense),
        },
    }
}

fn text_problem(value: &str, font: FontFace, size_pt: f64, limit: f64) -> Option<PreflightKindDto> {
    match Font::get(font).text_width_mm(value, size_pt) {
        Ok(width) if width > limit + TEXT_WIDTH_TOLERANCE_MM => Some(PreflightKindDto::TooWide),
        Ok(_) => None,
        Err(_) => Some(PreflightKindDto::UnsupportedCharacter),
    }
}

/// The space a column needs at 1 pt in the selected font.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct TextMetricsDto {
    /// The widest value's advance width at 1 pt, in mm.
    pub width_per_pt_mm: f64,
    /// The font's cap height at 1 pt, in mm.
    pub cap_height_per_pt_mm: f64,
    /// The largest outline width and height over all values, in mm.
    pub ink_width_per_pt_mm: f64,
    pub ink_height_per_pt_mm: f64,
}

/// The widest value of `column` over every row in `font`; `None` when the
/// column is not in the data or no value can be measured.
pub async fn text_metrics(
    state: &AppState,
    id: &str,
    column: &str,
    font: FontDto,
) -> Result<Option<TextMetricsDto>, CommandError> {
    let (columns, rows) = {
        let conn = state.lock_db()?;
        Projects::new(&conn, &SystemClock).get_wristband(id)?;
        let datasets = Datasets::new(&conn, &SystemClock);
        let data = datasets.data(id)?;
        let rows = all_rows(&datasets, id, data.row_count)?;
        (data.columns, rows)
    };
    let column = column.to_owned();
    tauri::async_runtime::spawn_blocking(move || widest(&columns, &rows, &column, font))
        .await
        .map_err(|e| CommandError::failed("error.canvas.measureFailed", e))
}

pub(crate) fn widest(
    columns: &[ColumnDto],
    rows: &[Vec<String>],
    column: &str,
    font: FontDto,
) -> Option<TextMetricsDto> {
    let index = column_index(columns, column)?;
    let font = Font::get(match font {
        FontDto::GeistMonoBold => FontFace::GeistMonoBold,
        FontDto::GeistBold => FontFace::GeistBold,
    });
    let [advance, ink_width, ink_height] = rows
        .iter()
        .filter_map(|cells| {
            let value = cells.get(index).map_or("", String::as_str);
            if value.chars().count() > MAX_VALUE_CHARS {
                return None;
            }
            let (advance, bounds) = font.text_metrics_mm(value, 1.0).ok()?;
            let [l, b, r, t] = bounds.unwrap_or_default();
            Some([advance, r - l, t - b])
        })
        .reduce(|[a, w, h], [advance, width, height]| {
            [a.max(advance), w.max(width), h.max(height)]
        })?;
    Some(TextMetricsDto {
        width_per_pt_mm: advance,
        cap_height_per_pt_mm: font.cap_height_mm(1.0),
        ink_width_per_pt_mm: ink_width,
        ink_height_per_pt_mm: ink_height,
    })
}
