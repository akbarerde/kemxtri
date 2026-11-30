//! Generate: the print-ready PDF of imposed sheets and the matching data
//! file, written into a folder, then the run is logged and the wristband
//! locked. Spans projects (names, security cut), artwork, dataset (rows,
//! data file, lock), merge (layout, slots), export (runs) and the engine.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use kemxtri_artwork::Artworks;
use kemxtri_dataset::{ColumnDto, Datasets};
use kemxtri_engine::artwork::PlacedArtwork;
use kemxtri_engine::pdf::SlotTransform;
use kemxtri_engine::sheet::SheetWriter;
use kemxtri_engine::wristband::WristbandScene;
use kemxtri_export::{Exports, RunDto, RunInput, ScopeDto};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_merge::{
    CutDto, ElementDto, Layouts, SLOTS_PER_SHEET, engine_element, sheet_count, slot,
};
use kemxtri_projects::{Projects, SecurityCutDto, WristbandDto};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::error::{CommandError, MessageDto};
use crate::server_link;
use crate::state::AppState;
use crate::workflows::canvas::{RecordPreviewDto, column_index, drawable, preflight, row_values};
use crate::workflows::preview::{ArtworkFile, load_artwork, png_image};
use crate::workflows::{status, stock};

/// Rows read per query.
const PAGE: u32 = 1000;

/// Rows added since the latest run, and where their sheets start.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewRowsDto {
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
}

/// What Generate would do for a wristband.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GeneratePlanDto {
    pub row_count: u32,
    /// Sheets for all rows.
    pub sheets_all: u32,
    pub latest: Option<RunDto>,
    /// Offered when the wristband is still locked from its latest run and
    /// rows were added after it.
    pub new_rows: Option<NewRowsDto>,
    /// The highest "PAGE." printed: sheets 1 to this can be reprinted, while
    /// the wristband is still locked from its runs.
    pub reprint_sheets: Option<u32>,
    /// `<project>-<wristband>`, safe as a file name.
    pub file_base: String,
    /// "xlsx" or "csv".
    pub data_extension: String,
}

/// Sheets "PAGE. first" to "PAGE. last" (both included).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SheetRangeDto {
    pub first: u32,
    pub last: u32,
}

/// Sent after each sheet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GenerateProgressDto {
    pub sheets_done: u32,
    pub sheets_total: u32,
}

/// What a finished run wrote.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GenerateResultDto {
    pub pdf_path: String,
    /// None for a reprint: only the PDF is written.
    pub data_path: Option<String>,
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
    pub last_sheet: u32,
}

/// `name` with the characters Windows forbids in file names replaced by
/// "-", and no trailing dots or spaces; `fallback` when nothing is left.
pub(crate) fn file_safe(name: &str, fallback: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let safe = replaced.trim().trim_end_matches(['.', ' ']);
    if safe.is_empty() {
        fallback.to_owned()
    } else {
        safe.to_owned()
    }
}

fn cut_of(wristband: &WristbandDto) -> CutDto {
    match wristband.security_cut {
        SecurityCutDto::Left => CutDto::Left,
        SecurityCutDto::Right => CutDto::Right,
    }
}

/// The plan for `id`, read under one lock.
fn plan_on(conn: &rusqlite::Connection, id: &str) -> Result<GeneratePlanDto, CommandError> {
    super::codes::ensure_no_clash(conn, id)?;
    let projects = Projects::new(conn, &SystemClock);
    let wristband = projects.get_wristband(id)?;
    let project = projects.get_project(&wristband.project_id)?;
    let datasets = Datasets::new(conn, &SystemClock);
    let data = datasets.data(id)?;
    let row_count = data.row_count;
    let exports = Exports::new(conn, &SystemClock);
    let latest = exports.latest(id)?;
    // What was printed holds only while the wristband stays locked:
    // unlocking allows replacing the data or the canvas. Reprints print
    // nothing new, so "New rows only" continues from the printed output.
    let printed = if datasets.is_export_locked(id)? {
        exports.last_printed(id)?
    } else {
        None
    };
    let new_rows = printed
        .as_ref()
        .filter(|run| run.last_row < row_count)
        .map(|run| NewRowsDto {
            first_row: run.last_row + 1,
            last_row: row_count,
            first_sheet: run.last_sheet + 1,
        });
    let reprint_sheets = printed.as_ref().map(|run| run.last_sheet);
    Ok(GeneratePlanDto {
        row_count,
        sheets_all: sheet_count(row_count),
        latest,
        new_rows,
        reprint_sheets,
        file_base: format!(
            "{}-{}",
            file_safe(&project.name, "Project"),
            file_safe(&wristband.name, "Wristband")
        ),
        data_extension: datasets.data_extension(id)?.to_owned(),
    })
}

pub fn plan(state: &AppState, id: &str) -> Result<GeneratePlanDto, CommandError> {
    let conn = state.lock_db()?;
    plan_on(&conn, id)
}

/// Everything a run needs, read under the database lock.
struct Job {
    wristband: WristbandDto,
    artwork: Option<ArtworkFile>,
    elements: Vec<ElementDto>,
    columns: Vec<ColumnDto>,
    /// Rows `first_row..`, in order.
    rows: Vec<Vec<String>>,
    first_row: u32,
    /// Each sheet in print order: its "PAGE." number and its rows.
    pages: Vec<Page>,
    /// The data file and where it goes (none for a reprint).
    data: Option<(Vec<u8>, PathBuf)>,
    pdf_path: PathBuf,
}

/// One sheet: "PAGE. `no`", holding `rows[start..start + count]`.
struct Page {
    no: u32,
    start: usize,
    count: usize,
}

/// `rows` rows on sheets from "PAGE. `first_sheet`", 30 to a sheet.
fn full_pages(first_sheet: u32, rows: usize) -> Vec<Page> {
    let per = SLOTS_PER_SHEET as usize;
    (0..rows)
        .step_by(per)
        .zip(first_sheet..)
        .map(|(start, no)| Page {
            no,
            start,
            count: per.min(rows - start),
        })
        .collect()
}

/// Clears the running flag however the run ends.
struct Running<'a>(&'a AppState);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.generation.running.store(false, Ordering::SeqCst);
    }
}

fn read_rows(
    datasets: &Datasets<'_>,
    id: &str,
    first_row: u32,
    last_row: u32,
) -> Result<Vec<Vec<String>>, CommandError> {
    let mut rows = Vec::with_capacity((last_row + 1 - first_row) as usize);
    let mut offset = first_row - 1;
    while offset < last_row {
        let limit = PAGE.min(last_row - offset);
        rows.extend(
            datasets
                .rows(id, offset, limit)?
                .rows
                .into_iter()
                .map(|r| r.cells),
        );
        offset += limit;
    }
    Ok(rows)
}

/// Generates the PDF and the data file into `folder`, then logs the run,
/// locks the wristband and syncs its status.
pub async fn generate(
    state: &AppState,
    id: &str,
    folder: &str,
    scope: ScopeDto,
    sheets: Option<SheetRangeDto>,
    overwrite: bool,
    on_progress: Channel<GenerateProgressDto>,
) -> Result<GenerateResultDto, CommandError> {
    let flags = &state.generation;
    if flags
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err(CommandError::conflict(
            "generation",
            Message::new("error.generate.running"),
        ));
    }
    let _running = Running(state);
    flags.cancel.store(false, Ordering::SeqCst);

    let folder = Path::new(folder);
    if !folder.is_dir() {
        return Err(CommandError::not_found(Message::new(
            "error.folderNotFound",
        )));
    }
    let job = {
        let conn = state.lock_db()?;
        let plan = plan_on(&conn, id)?;
        let projects = Projects::new(&conn, &SystemClock);
        let wristband = projects.get_wristband(id)?;
        crate::sync::projects::edit_wristband(&conn, id)?;
        let datasets = Datasets::new(&conn, &SystemClock);
        let data = datasets.data(id)?;
        let artwork = Artworks::new(&conn, &SystemClock, &state.assets_dir).bytes(id)?;
        let elements = Layouts::new(&conn, &SystemClock).get(id)?.elements;
        if artwork.is_none() || data.source.is_none() || data.row_count == 0 || elements.is_empty()
        {
            return Err(CommandError::validation(
                "wristband",
                Message::new("error.generate.notReady"),
            ));
        }
        let (first_row, last_row, pages, name) = match scope {
            ScopeDto::All => (
                1,
                data.row_count,
                full_pages(1, data.row_count as usize),
                plan.file_base.clone(),
            ),
            ScopeDto::NewRows => {
                let new = plan.new_rows.ok_or_else(|| {
                    CommandError::validation("scope", Message::new("error.generate.noNewRows"))
                })?;
                (
                    new.first_row,
                    new.last_row,
                    full_pages(new.first_sheet, (new.last_row + 1 - new.first_row) as usize),
                    format!("{} rows {}-{}", plan.file_base, new.first_row, new.last_row),
                )
            }
            ScopeDto::Reprint => {
                let (first_row, last_row, pages) = reprint_pages(&conn, id, &plan, sheets)?;
                let name = match (pages.first(), pages.last()) {
                    (Some(a), Some(b)) if a.no == b.no => {
                        format!("{} sheet {}", plan.file_base, a.no)
                    }
                    (Some(a), Some(b)) => format!("{} sheets {}-{}", plan.file_base, a.no, b.no),
                    _ => plan.file_base.clone(),
                };
                (first_row, last_row, pages, name)
            }
        };
        let rows = read_rows(&datasets, id, first_row, last_row)?;
        // A reprint's codes went out with the run that printed them.
        let data_file = if scope == ScopeDto::Reprint {
            None
        } else if plan.data_extension == "csv" {
            Some(datasets.csv_rows(id, first_row, last_row)?.into_bytes())
        } else {
            Some(datasets.xlsx(id, first_row, last_row)?)
        };
        Job {
            wristband,
            artwork,
            elements,
            columns: data.columns,
            rows,
            first_row,
            pages,
            data: data_file.map(|bytes| {
                (
                    bytes,
                    folder.join(format!("{name}.{}", plan.data_extension)),
                )
            }),
            pdf_path: folder.join(format!("{name}.pdf")),
        }
    };

    if !preflight(&job.elements, &job.columns, &job.rows).is_empty() {
        return Err(CommandError::validation(
            "rows",
            Message::new("error.generate.hasProblems"),
        ));
    }
    if !overwrite {
        let existing: Vec<String> = std::iter::once(&job.pdf_path)
            .chain(job.data.as_ref().map(|(_, path)| path))
            .filter(|p| p.exists())
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect();
        if let [first, rest @ ..] = existing.as_slice() {
            let text = match rest.first() {
                None => Message::new("error.generate.fileExists").with("file", first.as_str()),
                Some(second) => Message::new("error.generate.filesExist")
                    .with("first", first.as_str())
                    .with("second", second.as_str()),
            };
            return Err(CommandError::conflict("files", text));
        }
    }

    // Every sheet printed takes one of the material's. Online, they are
    // taken on the server before anything is built (with too few on hand,
    // nothing is printed) and go back if the files never appear. Offline,
    // Studio prints within the sheets the server reserved for the wristband
    // as of the last sync, and reports the run afterwards (see below).
    let run_key = uuid::Uuid::now_v7().to_string();
    let sheets_needed = job.pages.len() as u32;
    let offline = !server_link::reachable_now(state);
    let mut event: Option<serde_json::Value> = None;
    {
        let first_sheet = job.pages.first().map_or(1, |p| p.no);
        let last_sheet = job.pages.last().map_or(1, |p| p.no);
        // Reprints use sheets too. The sheets are named as they are
        // printed on them ("PAGE. n"), the same in every UI language.
        let project_name = {
            let conn = state.lock_db()?;
            Projects::new(&conn, &SystemClock)
                .get_project(&job.wristband.project_id)?
                .name
        };
        let pages = if first_sheet == last_sheet {
            format!("PAGE. {first_sheet}")
        } else {
            format!("PAGE. {first_sheet}–{last_sheet}")
        };
        let reference = stock_reference(&project_name, &job.wristband.name, &pages);
        if offline {
            // Within what is reserved, less the runs not yet reported.
            server_link::ensure_offline_allowed(state, id, sheets_needed)?;
            event = Some(serde_json::json!({
                "runKey": run_key,
                "wristbandId": id,
                "material": job.wristband.material,
                "sheets": sheets_needed,
                "reference": reference,
                "printedAtMs": kemxtri_kernel::clock::Clock::now_unix_ms(&SystemClock),
            }));
        } else {
            // Open until the files are published: should the app close before
            // that, the sheets go back at the next start.
            server_link::begin_run(state, id, &run_key)?;
            if let Err(error) = server_link::take_sheets(
                state,
                id,
                &job.wristband.material,
                sheets_needed,
                &reference,
                &run_key,
            ) {
                // The server may have taken them before the reply was lost.
                server_link::return_run(state, &run_key);
                return Err(error);
            }
        }
    }
    // Never called while holding the database lock: it may wait on the server.
    // Offline, the run is reported only once it is recorded, so a failure
    // before that has nothing to undo.
    let give_back = || {
        if offline {
            server_link::undo_offline_run(state, &run_key);
        } else {
            server_link::return_run(state, &run_key);
        }
    };

    let cancel = flags.cancel.clone();
    let built = tauri::async_runtime::spawn_blocking(move || {
        let pdf = build_pdf(&job, &on_progress, || cancel.load(Ordering::SeqCst))?;
        Ok::<_, CommandError>((job, pdf))
    })
    .await
    .map_err(|e| CommandError::failed("error.generate.failed", e))
    .and_then(|built| built);
    let (job, pdf) = match built {
        Ok(built) => built,
        Err(error) => {
            give_back();
            return Err(error);
        }
    };
    // The files appear only once the run and the lock are recorded: printed
    // codes are never left unlocked. Should moving them fail after that,
    // the run stays and generating again writes the same output.
    let pdf_part = match write_part(&job.pdf_path, &pdf) {
        Ok(part) => part,
        Err(error) => {
            give_back();
            return Err(error);
        }
    };
    let data_part = match &job.data {
        None => None,
        Some((bytes, path)) => match write_part(path, bytes) {
            Ok(part) => Some((part, path.clone())),
            Err(error) => {
                let _ = std::fs::remove_file(&pdf_part);
                give_back();
                return Err(error);
            }
        },
    };
    let remove_parts = || {
        let _ = std::fs::remove_file(&pdf_part);
        if let Some((part, _)) = &data_part {
            let _ = std::fs::remove_file(part);
        }
    };

    let last_row = job.first_row + job.rows.len() as u32 - 1;
    let first_sheet = job.pages.first().map_or(1, |p| p.no);
    let last_sheet = job.pages.last().map_or(1, |p| p.no);
    // Keep the stock locked until publishing succeeds or the sheets are returned.
    let conn = match state.lock_db() {
        Ok(conn) => conn,
        Err(error) => {
            remove_parts();
            give_back();
            return Err(error);
        }
    };
    let recorded = (|| -> Result<(), CommandError> {
        let tx = conn.unchecked_transaction()?;
        Exports::new(&tx, &SystemClock).record(RunInput {
            wristband_id: id.to_owned(),
            project_id: job.wristband.project_id.clone(),
            scope,
            first_row: job.first_row,
            last_row,
            first_sheet,
            last_sheet,
        })?;
        // A reprint prints nothing new: the lock and the status stay.
        if scope != ScopeDto::Reprint {
            Datasets::new(&tx, &SystemClock).lock(id)?;
            status::sync(&tx, &state.assets_dir, id)?;
        }
        // Offline: the run is reported to the server in the same transaction,
        // ahead of the facts that follow from it.
        if let Some(event) = &event {
            server_link::record_offline_run(&tx, id, &run_key, event)?;
        }
        stock::sync_reservation(&tx, id)?;
        tx.commit()?;
        Ok(())
    })();
    if let Err(error) = recorded {
        drop(conn);
        remove_parts();
        give_back();
        return Err(error);
    }
    // Publish the printable file last, so failed data output never leaves a PDF behind.
    let moved = match &data_part {
        Some((part, path)) => commit_part(part, path),
        None => Ok(()),
    }
    .and_then(|()| commit_part(&pdf_part, &job.pdf_path));
    if let Err(error) = moved {
        drop(conn);
        remove_parts();
        // Nothing was printed: the sheets go back (the run stays, so
        // generating again writes the same output and takes them again).
        give_back();
        return Err(error);
    }
    drop(conn);
    server_link::finish_run(state, &run_key);
    Ok(GenerateResultDto {
        pdf_path: job.pdf_path.to_string_lossy().into_owned(),
        data_path: job
            .data
            .as_ref()
            .map(|(_, path)| path.to_string_lossy().into_owned()),
        first_row: job.first_row,
        last_row,
        first_sheet,
        last_sheet,
    })
}

/// The rows and pages of a reprint of `sheets`, as they were printed.
fn reprint_pages(
    conn: &rusqlite::Connection,
    id: &str,
    plan: &GeneratePlanDto,
    sheets: Option<SheetRangeDto>,
) -> Result<(u32, u32, Vec<Page>), CommandError> {
    let printed = plan.reprint_sheets.ok_or_else(|| {
        CommandError::validation("scope", Message::new("error.generate.notPrinted"))
    })?;
    let out_of_range = || {
        CommandError::validation(
            "sheets",
            Message::new("error.generate.sheetRange").with("printed", printed),
        )
    };
    let range = sheets
        .filter(|r| 1 <= r.first && r.first <= r.last && r.last <= printed)
        .ok_or_else(out_of_range)?;
    let printed_sheets = Exports::new(conn, &SystemClock)
        .printed_sheets(id, range.first, range.last, SLOTS_PER_SHEET)?
        .ok_or_else(out_of_range)?;
    let (Some(first), Some(last)) = (printed_sheets.first(), printed_sheets.last()) else {
        return Err(out_of_range());
    };
    let (first_row, last_row) = (first.first_row, last.last_row);
    // Printed sheets hold consecutive rows, so each page is a slice of
    // `first_row..=last_row`.
    let pages = printed_sheets
        .iter()
        .map(|s| {
            let start = s
                .first_row
                .checked_sub(first_row)
                .ok_or_else(out_of_range)?;
            Ok(Page {
                no: s.sheet,
                start: start as usize,
                count: (s.last_row + 1 - s.first_row) as usize,
            })
        })
        .collect::<Result<_, CommandError>>()?;
    Ok((first_row, last_row, pages))
}

/// Asks the running generation, if any, to stop after its current sheet.
pub fn cancel(state: &AppState) {
    state.generation.cancel.store(true, Ordering::SeqCst);
}

fn write_failed(path: &Path, error: &std::io::Error) -> CommandError {
    let path = path.display().to_string();
    kemxtri_postgres::error::CommandError::Database {
        message: format!("Couldn't write {path}: {error}"),
        text: Message::new("error.generate.cantWrite")
            .with("path", path)
            .with("detail", error.to_string())
            .into(),
    }
    .into()
}

/// Writes `bytes` beside `path` as `<name>.part`; returns that path.
fn write_part(path: &Path, bytes: &[u8]) -> Result<PathBuf, CommandError> {
    let part = path.with_extension(format!(
        "{}.part",
        path.extension()
            .map(|e| e.to_string_lossy())
            .unwrap_or_default()
    ));
    std::fs::write(&part, bytes).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        write_failed(path, &e)
    })?;
    Ok(part)
}

/// Moves a written part into place, replacing an older file.
fn commit_part(part: &Path, path: &Path) -> Result<(), CommandError> {
    std::fs::rename(part, path).map_err(|e| write_failed(path, &e))
}

/// The sheets of `job`, reporting after each one; stops when `cancelled`.
fn build_pdf(
    job: &Job,
    on_progress: &Channel<GenerateProgressDto>,
    cancelled: impl Fn() -> bool,
) -> Result<Vec<u8>, CommandError> {
    let artwork = load_artwork(job.artwork.clone())?;
    let placed = artwork
        .as_ref()
        .map(|(artwork, fit)| PlacedArtwork { artwork, fit: *fit });
    let cut = cut_of(&job.wristband);
    let indexes: Vec<Option<usize>> = job
        .elements
        .iter()
        .map(|e| column_index(&job.columns, &e.column))
        .collect();
    let total = job.pages.len() as u32;
    let mut writer = SheetWriter::new();
    for (k, page) in job.pages.iter().enumerate() {
        let chunk = job
            .rows
            .get(page.start..page.start + page.count)
            .ok_or_else(|| {
                CommandError::render(
                    Message::new("error.generate.emptySheet").with("sheet", page.no),
                )
            })?;
        if cancelled() {
            return Err(CommandError::validation(
                "generation",
                Message::new("error.generate.cancelled"),
            ));
        }
        let elements: Vec<Vec<_>> = chunk
            .iter()
            .map(|cells| {
                job.elements
                    .iter()
                    .zip(&indexes)
                    .map(|(dto, index)| {
                        let value = index.and_then(|i| cells.get(i)).map_or("", String::as_str);
                        engine_element(dto, value)
                    })
                    .collect()
            })
            .collect();
        let slots: Vec<_> = elements
            .iter()
            .enumerate()
            .map(|(p, els)| {
                let s = slot(p as u32, cut);
                (
                    SlotTransform {
                        x_mm: s.x_mm,
                        y_mm: s.y_mm,
                        rotate_180: s.rotate_180,
                    },
                    WristbandScene {
                        artwork: placed,
                        elements: els,
                    },
                )
            })
            .collect();
        writer.add_sheet(page.no, &slots)?;
        let _ = on_progress.send(GenerateProgressDto {
            sheets_done: k as u32 + 1,
            sheets_total: total,
        });
    }
    Ok(writer.finish())
}

/// Sheet `sheet_no` (numbered as for all rows) with the supplied layout, as it
/// prints. Elements that can't be drawn are left out and named.
pub async fn sheet_preview(
    state: &AppState,
    id: &str,
    sheet_no: u32,
    width_px: u32,
    elements: Vec<ElementDto>,
) -> Result<RecordPreviewDto, CommandError> {
    Layouts::validate(&elements)?;
    let (wristband, artwork, columns, rows) = {
        let conn = state.lock_db()?;
        let wristband = Projects::new(&conn, &SystemClock).get_wristband(id)?;
        let datasets = Datasets::new(&conn, &SystemClock);
        let data = datasets.data(id)?;
        if sheet_no == 0 || sheet_no > sheet_count(data.row_count) {
            return Err(CommandError::not_found(
                Message::new("error.generate.sheetMissing").with("sheet", sheet_no),
            ));
        }
        let first = (sheet_no - 1) * SLOTS_PER_SHEET + 1;
        let last = (sheet_no * SLOTS_PER_SHEET).min(data.row_count);
        (
            wristband,
            Artworks::new(&conn, &SystemClock, &state.assets_dir).bytes(id)?,
            data.columns,
            read_rows(&datasets, id, first, last)?,
        )
    };
    let width = width_px.clamp(400, 4000);
    tauri::async_runtime::spawn_blocking(move || {
        let artwork = load_artwork(artwork)?;
        let placed = artwork
            .as_ref()
            .map(|(artwork, fit)| PlacedArtwork { artwork, fit: *fit });
        let cut = cut_of(&wristband);
        let values: Vec<Vec<Option<String>>> = rows
            .iter()
            .map(|cells| row_values(&elements, &columns, cells))
            .collect();
        let mut problems = Vec::new();
        let drawn: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(p, row)| {
                let (els, row_problems) = drawable(&elements, row);
                let row_no = (sheet_no - 1) * SLOTS_PER_SHEET + p as u32 + 1;
                problems.extend(row_problems.into_iter().map(|problem| {
                    MessageDto::from(
                        Message::new("error.canvas.row")
                            .with("row", row_no)
                            .with("problem", problem),
                    )
                }));
                els
            })
            .collect();
        let slots: Vec<_> = drawn
            .iter()
            .enumerate()
            .map(|(p, els)| {
                let s = slot(p as u32, cut);
                (
                    SlotTransform {
                        x_mm: s.x_mm,
                        y_mm: s.y_mm,
                        rotate_180: s.rotate_180,
                    },
                    WristbandScene {
                        artwork: placed,
                        elements: els,
                    },
                )
            })
            .collect();
        let mut writer = SheetWriter::new();
        writer.add_sheet(sheet_no, &slots)?;
        let image = png_image(&writer.finish(), width)?;
        Ok(RecordPreviewDto { image, problems })
    })
    .await
    .map_err(|e| CommandError::failed("error.canvas.previewFailed", e))?
}

/// `<project> · <wristband> · <pages>` in at most 60 characters (a stock
/// reference's limit): the names are shortened, the pages kept.
fn stock_reference(project: &str, wristband: &str, pages: &str) -> String {
    let names = format!("{project} · {wristband}");
    let room = 60usize.saturating_sub(pages.chars().count() + 3);
    let names: String = if names.chars().count() > room {
        let kept: String = names.chars().take(room.saturating_sub(1)).collect();
        format!("{kept}…")
    } else {
        names
    };
    format!("{names} · {pages}")
}
