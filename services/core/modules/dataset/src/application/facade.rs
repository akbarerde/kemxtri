//! The public use cases of the dataset module.

use kemxtri_kernel::clock::{Clock, js_timestamp_ms};
use kemxtri_kernel::message::Message;
use rusqlite::Connection;

use std::collections::HashSet;

use super::dto::{
    AppendCheckDto, CodeSearch, CodeSourceDto, CodeStatusDto, CodeTotalsDto, ColumnDto,
    ColumnInput, ColumnKindDto, DataDto, DataSourceDto, EditColumnsInput, IssuedCodeDto, RowDto,
    RowsPageDto,
};
use super::error::{DatasetsError, Locked};
use super::files;
use super::ports::{DatasetRepository, Source, SourceRow};
use super::registry::{CodeRegistry, LocalOnly, RegistryError};
use crate::domain::column::{column_name, imported_names};
use crate::domain::{Column, ColumnKind, DomainError, generate};
use crate::infrastructure::random::OsRandom;
use crate::infrastructure::sqlite::SqliteDatasetRepository;

type Result<T> = std::result::Result<T, DatasetsError>;

/// The most rows a wristband (or one import) can have: the projects
/// module's largest quantity.
pub(crate) const MAX_ROWS: usize = 100_000;
/// The most columns an imported file can have.
pub(crate) const MAX_IMPORTED_COLUMNS: usize = 50;
/// The longest page of rows.
const PAGE_MAX: u32 = 1_000;
/// Rows written per insert batch while filling created data.
const BATCH: u32 = 5_000;

/// Dataset use cases over one SQLite connection.
///
/// Wristbands and projects are known only by id; what this module needs
/// from them (the quantity) is passed in.
pub struct Datasets<'a> {
    repo: SqliteDatasetRepository<'a>,
    clock: &'a dyn Clock,
    registry: &'a dyn CodeRegistry,
}

/// The most times a batch of drawn codes is redrawn for the codes another PC
/// already has.
const MAX_REDRAWS: u32 = 10;

fn registry_error(error: RegistryError) -> DatasetsError {
    match error {
        RegistryError::Unavailable => {
            DatasetsError::invalid("columns", Message::new("error.dataset.needServer"))
        }
        RegistryError::RangeTaken => {
            DatasetsError::invalid("columns", Message::new("error.dataset.numberRangeTaken"))
        }
        RegistryError::Failed(detail) => DatasetsError::Storage(detail),
    }
}

impl<'a> Datasets<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]).
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self::with_registry(conn, clock, &LocalOnly)
    }

    /// The facade with the registry the new codes are drawn against (see
    /// [`CodeRegistry`]): the codes it issues are unique across every PC.
    pub fn with_registry(
        conn: &'a Connection,
        clock: &'a dyn Clock,
        registry: &'a dyn CodeRegistry,
    ) -> Self {
        Self {
            repo: SqliteDatasetRepository::new(conn),
            clock,
            registry,
        }
    }

    /// The wristband's columns, row count and lock state.
    pub fn data(&self, wristband_id: &str) -> Result<DataDto> {
        let source = self.repo.source(wristband_id)?;
        let columns = self.repo.columns(wristband_id)?;
        let locked_at = self.repo.locked_at(wristband_id)?;
        Ok(DataDto {
            wristband_id: wristband_id.to_owned(),
            source: source.as_ref().map(|s| source_dto(s.kind)),
            file_name: source.as_ref().and_then(|s| s.file_name.clone()),
            columns: columns.iter().map(column_dto).collect(),
            row_count: source.as_ref().map_or(0, |s| s.row_count),
            locked: locked_at.is_some(),
            locked_at_ms: locked_at.map(js_timestamp_ms),
        })
    }

    /// Where the wristband's data came from, if it has any.
    pub fn source(&self, wristband_id: &str) -> Result<Option<DataSourceDto>> {
        Ok(self.repo.source(wristband_id)?.map(|s| source_dto(s.kind)))
    }

    /// Checks columns for Create Data with `rows` rows, without storing.
    pub fn check_columns(&self, columns: &[ColumnInput], rows: u32) -> Result<()> {
        created_columns(columns, rows).map(|_| ())
    }

    /// Replaces the wristband's data with `rows` rows of new columns. The
    /// UIDs of the data it replaces are retired.
    pub fn create(
        &self,
        wristband_id: &str,
        project_id: &str,
        columns: &[ColumnInput],
        rows: u32,
    ) -> Result<()> {
        self.ensure_unlocked(wristband_id, Locked::Data)?;
        let columns = created_columns(columns, rows)?;
        let now = self.clock.now_unix_ms();
        let source = SourceRow {
            project_id: project_id.to_owned(),
            kind: Source::Created,
            file_name: None,
            row_count: rows,
        };
        self.repo.atomically(|| {
            self.retire_all_codes(wristband_id, now)?;
            self.repo.replace(wristband_id, &source, &columns, now)?;
            self.fill(wristband_id, project_id, &columns, 1, rows, now)
        })
    }

    /// Rebuilds the column layout with stored values for surviving columns
    /// whose generation rules are unchanged, including renamed UID columns.
    pub fn edit_created(
        &self,
        wristband_id: &str,
        columns: &[ColumnInput],
        edit: &EditColumnsInput,
    ) -> Result<()> {
        let stale = || DatasetsError::invalid("columns", Message::new("error.data.changed"));
        self.repo.atomically(|| {
            self.ensure_unlocked(wristband_id, Locked::Data)?;
            let source = self
                .repo
                .source(wristband_id)?
                .filter(|source| source.kind == Source::Created)
                .ok_or_else(stale)?;
            let old = self.repo.columns(wristband_id)?;
            if old.len() != edit.before.len()
                || !old.iter().zip(&edit.before).all(|(column, expected)| {
                    let actual = column_dto(column);
                    actual.name == expected.name && actual.kind == expected.kind
                })
            {
                return Err(stale());
            }
            let columns = created_columns(columns, source.row_count)?;
            let mut seen = HashSet::new();
            if columns.len() != edit.positions.len()
                || edit
                    .positions
                    .iter()
                    .flatten()
                    .any(|&i| i as usize >= old.len() || !seen.insert(i))
            {
                return Err(stale());
            }

            let keep: Vec<_> = columns
                .iter()
                .zip(&edit.positions)
                .map(|(column, pos)| {
                    pos.map(|i| i as usize)
                        .filter(|&i| old[i].kind == column.kind)
                })
                .collect();
            let kept: HashSet<_> = keep.iter().flatten().copied().collect();
            let retired_columns: Vec<_> = old
                .iter()
                .enumerate()
                .filter(|(i, column)| {
                    !kept.contains(i) && matches!(column.kind, ColumnKind::Uid { .. })
                })
                .map(|(i, _)| i)
                .collect();
            let rows = self.repo.rows(wristband_id, 1, source.row_count)?;
            if rows.len() != source.row_count as usize
                || rows
                    .iter()
                    .enumerate()
                    .any(|(i, (no, cells))| *no != i as u32 + 1 || cells.len() != old.len())
            {
                return Err(DatasetsError::Storage(
                    "Created data has incomplete rows.".into(),
                ));
            }

            let now = self.clock.now_unix_ms();
            let generated = columns
                .iter()
                .zip(&keep)
                .map(|(column, keep)| {
                    if keep.is_some() {
                        return Ok(Vec::new());
                    }
                    self.column_values(
                        wristband_id,
                        &source.project_id,
                        &column.kind,
                        1,
                        source.row_count,
                        now,
                    )
                })
                .collect::<Result<Vec<_>>>()?;

            self.repo.replace(wristband_id, &source, &columns, now)?;
            for batch in rows.chunks(BATCH as usize) {
                let mut retired = Vec::new();
                let mut updated = Vec::with_capacity(batch.len());
                for (no, cells) in batch {
                    let values = keep
                        .iter()
                        .zip(&generated)
                        .map(|(position, new)| {
                            position
                                .map_or_else(|| new[*no as usize - 1].clone(), |i| cells[i].clone())
                        })
                        .collect();
                    updated.push(values);
                    retired.extend(retired_columns.iter().map(|&i| cells[i].clone()));
                }
                self.retire_codes(wristband_id, &retired, now)?;
                self.repo.insert_rows(wristband_id, batch[0].0, &updated)?;
            }
            Ok(())
        })
    }

    /// Replaces the wristband's data with an imported table: `header`
    /// names the columns (empty names become "Column A", …) and every row
    /// is padded or cut to the header's length. The UIDs of the data it
    /// replaces are retired. An entered code present in the new table keeps
    /// its registration so Studio can reconcile it against the active layout.
    pub fn import(
        &self,
        wristband_id: &str,
        project_id: &str,
        file_name: &str,
        header: &[String],
        rows: Vec<Vec<String>>,
    ) -> Result<()> {
        self.ensure_unlocked(wristband_id, Locked::Data)?;
        if header.is_empty() || rows.is_empty() {
            return Err(DatasetsError::invalid(
                "file",
                Message::new("error.data.empty"),
            ));
        }
        if rows.len() > MAX_ROWS {
            return Err(DatasetsError::invalid(
                "file",
                Message::new("error.data.fileRows"),
            ));
        }
        if header.len() > MAX_IMPORTED_COLUMNS {
            return Err(DatasetsError::invalid(
                "file",
                Message::new("error.data.fileColumns"),
            ));
        }
        let width = header.len();
        let columns: Vec<Column> = imported_names(header)
            .into_iter()
            .map(|name| Column {
                name,
                kind: ColumnKind::Imported,
            })
            .collect();
        let rows: Vec<Vec<String>> = rows
            .into_iter()
            .map(|mut cells| {
                cells.resize(width, String::new());
                cells
            })
            .collect();
        let now = self.clock.now_unix_ms();
        let source = SourceRow {
            project_id: project_id.to_owned(),
            kind: Source::Imported,
            file_name: Some(file_name.to_owned()),
            row_count: rows.len() as u32,
        };
        self.repo.atomically(|| {
            let active = self.repo.active_codes(wristband_id)?;
            let mut removed: HashSet<&str> = active
                .iter()
                .filter(|(_, generated)| !generated)
                .map(|(code, _)| code.as_str())
                .collect();
            for cell in rows.iter().flatten() {
                if removed.is_empty() {
                    break;
                }
                removed.remove(cell.as_str());
            }
            let retired: Vec<String> = active
                .iter()
                .filter(|(code, generated)| *generated || removed.contains(code.as_str()))
                .map(|(code, _)| code.clone())
                .collect();
            self.retire_codes(wristband_id, &retired, now)?;
            self.repo.replace(wristband_id, &source, &columns, now)?;
            self.repo.insert_rows(wristband_id, 1, &rows)?;
            Ok(())
        })
    }

    /// Grows or shrinks created data to `rows` rows: new rows get fresh
    /// UIDs, continuing numbers and the static texts; removed rows' UIDs
    /// are retired. Nothing to do without data or at the same count.
    /// Imported data can't be resized; locked data can only grow.
    pub fn resize(&self, wristband_id: &str, project_id: &str, rows: u32) -> Result<()> {
        if rows == 0 || rows as usize > MAX_ROWS {
            return Err(DatasetsError::invalid(
                "quantity",
                Message::new("error.data.quantity"),
            ));
        }
        let Some(source) = self.repo.source(wristband_id)? else {
            return Ok(());
        };
        if source.row_count == rows {
            return Ok(());
        }
        if source.kind == Source::Imported {
            return Err(DatasetsError::invalid(
                "quantity",
                Message::new("error.data.quantityImported"),
            ));
        }
        // While locked, extra wristbands can still be added (new rows
        // continue the data); existing rows stay as printed.
        if rows < source.row_count {
            self.ensure_unlocked(wristband_id, Locked::Quantity)?;
        }
        let columns = self.repo.columns(wristband_id)?;
        for column in &columns {
            column
                .kind
                .check_rows(rows)
                .map_err(DatasetsError::domain("quantity"))?;
        }
        let now = self.clock.now_unix_ms();
        self.repo.atomically(|| {
            if rows > source.row_count {
                self.fill(
                    wristband_id,
                    project_id,
                    &columns,
                    source.row_count + 1,
                    rows,
                    now,
                )?;
            } else {
                let removed = self.repo.delete_rows_from(wristband_id, rows + 1)?;
                let uids = uid_cells(&columns, &removed);
                self.retire_codes(wristband_id, &uids, now)?;
            }
            self.repo.set_row_count(wristband_id, rows, now)?;
            Ok(())
        })
    }

    /// What adding `rows` (from a file with `header`, if it has one) to the
    /// wristband's imported data would do, without storing anything.
    pub fn check_append(
        &self,
        wristband_id: &str,
        header: Option<&[String]>,
        rows: &[Vec<String>],
    ) -> Result<AppendCheckDto> {
        let (source, columns) = self.append_target(wristband_id, header, rows)?;
        let existing: HashSet<Vec<String>> = self
            .all_rows(wristband_id, source.row_count)?
            .into_iter()
            .collect();
        let width = columns.len();
        let duplicate_count = rows
            .iter()
            .filter(|cells| existing.contains(&padded(cells, width)))
            .count() as u32;
        Ok(AppendCheckDto {
            row_count: rows.len() as u32,
            duplicate_count,
        })
    }

    /// Adds `rows` after the last row of the wristband's imported data and
    /// returns how many were added. Existing rows never change. Allowed
    /// while locked.
    pub fn append(
        &self,
        wristband_id: &str,
        header: Option<&[String]>,
        rows: Vec<Vec<String>>,
    ) -> Result<u32> {
        let (source, columns) = self.append_target(wristband_id, header, &rows)?;
        let width = columns.len();
        let rows: Vec<Vec<String>> = rows.iter().map(|cells| padded(cells, width)).collect();
        let added = rows.len() as u32;
        let now = self.clock.now_unix_ms();
        self.repo.atomically(|| {
            self.repo
                .insert_rows(wristband_id, source.row_count + 1, &rows)?;
            self.repo
                .set_row_count(wristband_id, source.row_count + added, now)?;
            Ok(added)
        })
    }

    /// Checks that a file's rows can be added: imported data, the same
    /// columns, and room for them.
    fn append_target(
        &self,
        wristband_id: &str,
        header: Option<&[String]>,
        rows: &[Vec<String>],
    ) -> Result<(SourceRow, Vec<Column>)> {
        let source = self
            .repo
            .source(wristband_id)?
            .filter(|s| s.kind == Source::Imported)
            .ok_or_else(|| {
                DatasetsError::invalid("file", Message::new("error.data.addToCreated"))
            })?;
        let columns = self.repo.columns(wristband_id)?;
        if rows.is_empty() {
            return Err(DatasetsError::invalid(
                "file",
                Message::new("error.data.empty"),
            ));
        }
        let width = header
            .map(<[String]>::len)
            .or_else(|| rows.iter().map(Vec::len).max())
            .unwrap_or(0);
        if width != columns.len() {
            return Err(DatasetsError::invalid(
                "file",
                Message::new("error.data.width")
                    .with("width", width)
                    .with("expected", columns.len()),
            ));
        }
        if let Some(header) = header {
            let wanted: Vec<String> = columns.iter().map(|c| c.name.to_lowercase()).collect();
            let given: Vec<String> = imported_names(header)
                .iter()
                .map(|n| n.to_lowercase())
                .collect();
            if wanted != given {
                let names: Vec<&str> = columns.iter().map(|c| c.name.as_str()).collect();
                return Err(DatasetsError::invalid(
                    "file",
                    Message::new("error.data.header").with("columns", names.join(", ")),
                ));
            }
        }
        if source.row_count as usize + rows.len() > MAX_ROWS {
            return Err(DatasetsError::invalid(
                "file",
                Message::new("error.data.maxRows"),
            ));
        }
        Ok((source, columns))
    }

    /// Every row's cells, in order.
    fn all_rows(&self, wristband_id: &str, total: u32) -> Result<Vec<Vec<String>>> {
        let mut out = Vec::with_capacity(total as usize);
        let mut first = 1;
        while first <= total {
            let last = (first + PAGE_MAX - 1).min(total);
            out.extend(
                self.repo
                    .rows(wristband_id, first, last)?
                    .into_iter()
                    .map(|(_, cells)| cells),
            );
            first = last + 1;
        }
        Ok(out)
    }

    /// Rows `offset + 1 ..= offset + limit` (`limit` at most 1,000).
    pub fn rows(&self, wristband_id: &str, offset: u32, limit: u32) -> Result<RowsPageDto> {
        let total = self.repo.source(wristband_id)?.map_or(0, |s| s.row_count);
        let limit = limit.min(PAGE_MAX);
        let first = offset.saturating_add(1);
        let last = offset.saturating_add(limit).min(total);
        let rows = if limit == 0 || first > last {
            Vec::new()
        } else {
            self.repo
                .rows(wristband_id, first, last)?
                .into_iter()
                .map(|(no, cells)| RowDto { no, cells })
                .collect()
        };
        Ok(RowsPageDto { total, rows })
    }

    /// Row 1, for previews; `None` without data.
    pub fn row_one(&self, wristband_id: &str) -> Result<Option<RowDto>> {
        Ok(self.rows(wristband_id, 0, 1)?.rows.into_iter().next())
    }

    /// The data as CSV: UTF-8 without BOM, CRLF line ends, the column names
    /// as header, values quoted only when needed.
    pub fn csv(&self, wristband_id: &str) -> Result<String> {
        let total = self.repo.source(wristband_id)?.map_or(0, |s| s.row_count);
        self.write_csv(wristband_id, 1, total)
    }

    /// Rows `first_row..=last_row` as CSV, in the same format as [`Self::csv`].
    pub fn csv_rows(&self, wristband_id: &str, first_row: u32, last_row: u32) -> Result<String> {
        self.check_range(wristband_id, first_row, last_row)?;
        self.write_csv(wristband_id, first_row, last_row)
    }

    /// Rows `first_row..=last_row` as an XLSX workbook: one sheet "Data",
    /// the column names as header, every cell as text.
    pub fn xlsx(&self, wristband_id: &str, first_row: u32, last_row: u32) -> Result<Vec<u8>> {
        self.check_range(wristband_id, first_row, last_row)?;
        let names: Vec<String> = self
            .repo
            .columns(wristband_id)?
            .into_iter()
            .map(|c| c.name)
            .collect();
        let mut rows = Vec::with_capacity((last_row - first_row + 1) as usize);
        let mut first = first_row;
        while first <= last_row {
            let last = (first + PAGE_MAX - 1).min(last_row);
            rows.extend(
                self.repo
                    .rows(wristband_id, first, last)?
                    .into_iter()
                    .map(|(_, c)| c),
            );
            first = last + 1;
        }
        files::xlsx(&names, &rows).map_err(DatasetsError::Storage)
    }

    /// The data file's extension: "csv" for data imported from a CSV file,
    /// otherwise "xlsx".
    pub fn data_extension(&self, wristband_id: &str) -> Result<&'static str> {
        let csv = self.repo.source(wristband_id)?.is_some_and(|s| {
            s.kind == Source::Imported
                && s.file_name
                    .as_deref()
                    .is_some_and(|n| n.to_lowercase().ends_with(".csv"))
        });
        Ok(if csv { "csv" } else { "xlsx" })
    }

    /// Refuses a row range outside the data.
    fn check_range(&self, wristband_id: &str, first_row: u32, last_row: u32) -> Result<()> {
        let total = self.repo.source(wristband_id)?.map_or(0, |s| s.row_count);
        if first_row < 1 || last_row < first_row || last_row > total {
            return Err(DatasetsError::invalid(
                "rows",
                Message::new("error.data.rowsMissing")
                    .with("first", first_row)
                    .with("last", last_row),
            ));
        }
        Ok(())
    }

    fn write_csv(&self, wristband_id: &str, first_row: u32, last_row: u32) -> Result<String> {
        let columns = self.repo.columns(wristband_id)?;
        let total = last_row;
        let mut writer = csv::WriterBuilder::new()
            .terminator(csv::Terminator::CRLF)
            .from_writer(Vec::new());
        let storage = |e: csv::Error| DatasetsError::Storage(e.to_string());
        // Spreadsheet formula injection: a formula-leading cell is written
        // as text (leading apostrophe), never evaluated by recipients.
        let csv_safe = |cell: &str| -> String {
            match cell.chars().next() {
                Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{cell}"),
                _ => cell.to_owned(),
            }
        };
        writer
            .write_record(columns.iter().map(|c| csv_safe(&c.name)))
            .map_err(storage)?;
        let mut first = first_row.max(1);
        while first <= total {
            let last = (first + PAGE_MAX - 1).min(total);
            for (_, cells) in self.repo.rows(wristband_id, first, last)? {
                let safe: Vec<String> = cells.iter().map(|c| csv_safe(c)).collect();
                writer.write_record(&safe).map_err(storage)?;
            }
            first = last + 1;
        }
        let bytes = writer
            .into_inner()
            .map_err(|e| DatasetsError::Storage(e.to_string()))?;
        String::from_utf8(bytes).map_err(|e| DatasetsError::Storage(e.to_string()))
    }

    /// Locks the wristband after export, promoting a manual lock.
    pub fn lock(&self, wristband_id: &str) -> Result<()> {
        if self.is_export_locked(wristband_id)? {
            return Ok(());
        }
        let now = self.clock.now_unix_ms();
        Ok(self.repo.set_lock(wristband_id, Some(true), now)?)
    }

    pub fn lock_manually(&self, wristband_id: &str) -> Result<()> {
        if self.is_locked(wristband_id)? {
            return Ok(());
        }
        Ok(self
            .repo
            .set_lock(wristband_id, Some(false), self.clock.now_unix_ms())?)
    }

    pub fn is_export_locked(&self, wristband_id: &str) -> Result<bool> {
        Ok(self.repo.is_export_locked(wristband_id)?)
    }

    /// Unlocks the wristband; the action is logged.
    pub fn unlock(&self, wristband_id: &str) -> Result<()> {
        if !self.is_locked(wristband_id)? {
            return Ok(());
        }
        Ok(self
            .repo
            .set_lock(wristband_id, None, self.clock.now_unix_ms())?)
    }

    pub fn is_locked(&self, wristband_id: &str) -> Result<bool> {
        Ok(self.repo.locked_at(wristband_id)?.is_some())
    }

    /// Fails with [`DatasetsError::Locked`] naming `what` when locked.
    pub fn ensure_unlocked(&self, wristband_id: &str, what: Locked) -> Result<()> {
        if self.is_locked(wristband_id)? {
            return Err(DatasetsError::Locked { what });
        }
        Ok(())
    }

    /// Forgets the wristband's data: its UIDs are retired (never issued
    /// again), its source, columns, rows and lock deleted.
    pub fn remove(&self, wristband_id: &str) -> Result<()> {
        let now = self.clock.now_unix_ms();
        self.repo.atomically(|| {
            self.retire_all_codes(wristband_id, now)?;
            self.repo.forget(wristband_id)?;
            Ok(())
        })
    }

    /// How many UIDs are in use across all projects.
    pub fn issued_count(&self) -> Result<u32> {
        Ok(self.repo.active_count()?)
    }

    /// Registry codes containing `query` (trimmed and uppercased: codes are
    /// uppercase), an exact match first, at most `limit`. Active codes come
    /// with their row.
    pub fn search_codes(&self, query: &str, limit: u32) -> Result<CodeSearch> {
        let needle = query.trim().to_uppercase();
        if needle.is_empty() || limit == 0 {
            return Ok(CodeSearch {
                matches: Vec::new(),
                more: false,
            });
        }
        let mut rows = self.repo.search_codes(&needle, limit + 1)?;
        let more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let matches = rows
            .into_iter()
            .map(|r| {
                let active = r.status == "active";
                let row = if active {
                    self.repo.code_row(&r.wristband_id, &r.code)?
                } else {
                    None
                };
                Ok(IssuedCodeDto {
                    source: match r.source.as_str() {
                        "imported" => CodeSourceDto::Imported,
                        "manual" => CodeSourceDto::Manual,
                        _ => CodeSourceDto::Generated,
                    },
                    status: if active {
                        CodeStatusDto::Active
                    } else {
                        CodeStatusDto::Retired
                    },
                    code: r.code,
                    wristband_id: r.wristband_id,
                    project_id: r.project_id,
                    issued_at_ms: js_timestamp_ms(r.issued_at_ms),
                    retired_at_ms: r.retired_at_ms.map(js_timestamp_ms),
                    row,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(CodeSearch { matches, more })
    }

    /// Active and retired UIDs in the registry.
    pub fn code_totals(&self) -> Result<CodeTotalsDto> {
        let (active, retired) = self.repo.code_counts()?;
        Ok(CodeTotalsDto { active, retired })
    }

    /// How many active codes of `wristband_ids` were also issued to other
    /// wristbands on this PC (after a project import, for its warning).
    pub fn codes_issued_elsewhere(&self, wristband_ids: &[String]) -> Result<u32> {
        Ok(self.repo.issued_elsewhere(wristband_ids)?)
    }

    /// The wristband's active codes (all of them) are retired here and in
    /// the registry.
    fn retire_all_codes(&self, wristband_id: &str, now: i64) -> Result<()> {
        let codes: Vec<_> = self
            .repo
            .active_codes(wristband_id)?
            .into_iter()
            .map(|(code, _)| code)
            .collect();
        self.repo.retire_all(wristband_id, now)?;
        if !codes.is_empty() {
            self.registry
                .retire(wristband_id, Some(&codes))
                .map_err(registry_error)?;
        }
        Ok(())
    }

    /// The wristband's `codes` are retired here and in the registry.
    fn retire_codes(&self, wristband_id: &str, codes: &[String], now: i64) -> Result<()> {
        self.repo.retire(wristband_id, codes, now)?;
        if codes.is_empty() {
            return Ok(());
        }
        self.registry
            .retire(wristband_id, Some(codes))
            .map_err(registry_error)
    }

    /// A code's row in the wristband's data, while the code is there.
    pub fn code_row(&self, wristband_id: &str, code: &str) -> Result<Option<u32>> {
        Ok(self.repo.code_row(wristband_id, code)?)
    }

    /// Adds rows `first..=last` of created columns, in batches: UIDs are
    /// drawn (unique against the registry, including earlier columns of
    /// this batch, which are issued first) and issued.
    fn fill(
        &self,
        wristband_id: &str,
        project_id: &str,
        columns: &[Column],
        first: u32,
        last: u32,
        now: i64,
    ) -> Result<()> {
        if first > last {
            return Ok(());
        }
        let count = last - first + 1;
        // One vector of cells per column, then transposed into rows.
        let mut by_column: Vec<Vec<String>> = Vec::with_capacity(columns.len());
        for column in columns {
            by_column.push(self.column_values(
                wristband_id,
                project_id,
                &column.kind,
                first,
                last,
                now,
            )?);
        }
        let mut start = 0;
        while start < count {
            let end = (start + BATCH).min(count);
            let rows: Vec<Vec<String>> = (start..end)
                .map(|i| by_column.iter().map(|c| c[i as usize].clone()).collect())
                .collect();
            self.repo.insert_rows(wristband_id, first + start, &rows)?;
            start = end;
        }
        Ok(())
    }

    fn column_values(
        &self,
        wristband_id: &str,
        project_id: &str,
        kind: &ColumnKind,
        first: u32,
        last: u32,
        now: i64,
    ) -> Result<Vec<String>> {
        match kind {
            ColumnKind::Uid { prefix, length } => {
                let taken = |code: &str| self.repo.ever_issued(code).unwrap_or(true);
                let mut rng = OsRandom::new();
                let mut codes = generate(prefix, *length, last - first + 1, &taken, &mut rng)
                    .map_err(DatasetsError::domain("columns"))?;
                // The codes are registered before they are used. The ones
                // another PC got first are drawn again, so the final data
                // holds no code a second wristband could print.
                let mut refused: HashSet<String> = HashSet::new();
                let mut batch = codes.clone();
                for round in 0.. {
                    let taken_by_others: Vec<String> = self
                        .registry
                        .register(wristband_id, project_id, "generated", &batch)
                        .map_err(registry_error)?;
                    if taken_by_others.is_empty() {
                        break;
                    }
                    if round + 1 >= MAX_REDRAWS {
                        return Err(DatasetsError::invalid(
                            "columns",
                            Message::new("error.dataset.codesExhausted"),
                        ));
                    }
                    refused.extend(taken_by_others.iter().cloned());
                    let kept: HashSet<&str> = codes
                        .iter()
                        .filter(|code| !refused.contains(*code))
                        .map(String::as_str)
                        .collect();
                    batch = generate(
                        prefix,
                        *length,
                        taken_by_others.len() as u32,
                        &|code: &str| taken(code) || refused.contains(code) || kept.contains(code),
                        &mut rng,
                    )
                    .map_err(DatasetsError::domain("columns"))?;
                    let mut fresh = batch.iter();
                    for code in &mut codes {
                        if refused.contains(code)
                            && let Some(next) = fresh.next()
                        {
                            *code = next.clone();
                        }
                    }
                }
                self.repo.issue(&codes, wristband_id, project_id, now)?;
                Ok(codes)
            }
            kind => {
                let codes: Vec<_> = (first..=last)
                    .map(|no| kind.computed(no).unwrap_or_default())
                    .collect();
                if matches!(kind, ColumnKind::Sequential { .. }) {
                    self.registry
                        .reserve_range(wristband_id, project_id, &codes)
                        .map_err(registry_error)?;
                }
                Ok(codes)
            }
        }
    }
}

/// Validates columns for Create Data.
fn created_columns(inputs: &[ColumnInput], rows: u32) -> Result<Vec<Column>> {
    let columns = inputs
        .iter()
        .map(|input| {
            let name = column_name(&input.name)?;
            let kind = match &input.kind {
                ColumnKindDto::Uid { prefix, length } => ColumnKind::uid(prefix, *length)?,
                ColumnKindDto::Sequential {
                    prefix,
                    digits,
                    start,
                } => ColumnKind::sequential(prefix, *digits, *start)?,
                ColumnKindDto::Static { value } => ColumnKind::static_text(value)?,
                ColumnKindDto::Imported => return Err(DomainError::ImportedKind),
            };
            Ok(Column { name, kind })
        })
        .collect::<std::result::Result<Vec<_>, DomainError>>()
        .map_err(DatasetsError::domain("columns"))?;
    crate::domain::column::check_created(&columns, rows)
        .map_err(DatasetsError::domain("columns"))?;
    Ok(columns)
}

/// `cells` padded with "" or cut to `width`.
fn padded(cells: &[String], width: usize) -> Vec<String> {
    let mut cells = cells.to_vec();
    cells.resize(width, String::new());
    cells
}

/// The UID cells of `rows` (cells at UID columns' positions).
fn uid_cells(columns: &[Column], rows: &[Vec<String>]) -> Vec<String> {
    let positions: Vec<usize> = columns
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c.kind, ColumnKind::Uid { .. }))
        .map(|(i, _)| i)
        .collect();
    rows.iter()
        .flat_map(|cells| positions.iter().filter_map(|&i| cells.get(i).cloned()))
        .collect()
}

fn source_dto(kind: Source) -> DataSourceDto {
    match kind {
        Source::Imported => DataSourceDto::Imported,
        Source::Created => DataSourceDto::Created,
    }
}

fn column_dto(column: &Column) -> ColumnDto {
    ColumnDto {
        name: column.name.clone(),
        kind: match &column.kind {
            ColumnKind::Uid { prefix, length } => ColumnKindDto::Uid {
                prefix: prefix.clone(),
                length: *length,
            },
            ColumnKind::Sequential {
                prefix,
                digits,
                start,
            } => ColumnKindDto::Sequential {
                prefix: prefix.clone(),
                digits: *digits,
                start: *start,
            },
            ColumnKind::Static { value } => ColumnKindDto::Static {
                value: value.clone(),
            },
            ColumnKind::Imported => ColumnKindDto::Imported,
        },
    }
}
