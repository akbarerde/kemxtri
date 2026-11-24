//! The public use cases of the dataset module.

use std::cell::RefCell;
use std::collections::HashMap;

use kemxtri_kernel::clock::Clock;
use rusqlite::Connection;

use super::dto::{
    AddOnsInput, CodeCheckDto, DatasetDto, NumberFormatDto, QrCharsetDto, QrFormatDto, QrSourceDto,
    RecordRowDto, RecordsPageDto, RowProblemDto,
};
use super::error::DatasetsError;
use super::ports::{DatasetRepository, QrSetup, QrSource};
use crate::domain::{
    CodeCheck, NumberFormat, QrCharset, QrFormat, check_codes, default_number_format,
    default_qr_format, generate,
};
use crate::infrastructure::random::OsRandom;
use crate::infrastructure::sqlite::SqliteDatasetRepository;

type Result<T> = std::result::Result<T, DatasetsError>;

/// The most codes a wristband (or one import) can have: the projects
/// module's largest quantity.
const MAX_CODES: usize = 100_000;
/// The longest page of the code list.
const PAGE_MAX: u32 = 1_000;
/// Row numbers listed per import problem before "and N more".
const LISTED_ROWS: usize = 10;

/// Dataset use cases over one SQLite connection.
///
/// Wristbands and projects are known only by id; what this module needs
/// from them (category, quantity, add-ons) is passed in.
pub struct Datasets<'a> {
    repo: SqliteDatasetRepository<'a>,
    clock: &'a dyn Clock,
}

impl<'a> Datasets<'a> {
    /// The facade over `conn` (schema from [`crate::migrations`]).
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock) -> Self {
        Self {
            repo: SqliteDatasetRepository::new(conn),
            clock,
        }
    }

    /// The wristband's data settings and state; formats not saved yet are
    /// the defaults for `category`.
    pub fn dataset(&self, wristband_id: &str, category: &str) -> Result<DatasetDto> {
        let setup = self.repo.qr_setup(wristband_id)?;
        let qr_format = setup
            .as_ref()
            .and_then(|s| s.format.clone())
            .unwrap_or_else(|| default_qr_format(category));
        let number_format = self.number_format_or_default(wristband_id, category)?;
        let locked_at = self.repo.locked_at(wristband_id)?;
        Ok(DatasetDto {
            wristband_id: wristband_id.to_owned(),
            qr_source: setup.map(|s| source_dto(s.source)),
            qr_format: qr_format_dto(&qr_format),
            qr_count: self.repo.record_count(wristband_id)?,
            number_format: number_format_dto(&number_format),
            locked: locked_at.is_some(),
            locked_at_ms: locked_at.map(|t| t as f64),
        })
    }

    /// Saves the number format after checking it fits `quantity` records.
    pub fn set_number_format(
        &self,
        wristband_id: &str,
        format: NumberFormatDto,
        quantity: u32,
    ) -> Result<()> {
        self.ensure_unlocked(wristband_id, "number format")?;
        let format = NumberFormat::new(&format.prefix, format.digits, format.start)
            .map_err(DatasetsError::domain("number_format"))?;
        format
            .check_quantity(quantity)
            .map_err(DatasetsError::domain("number_format"))?;
        Ok(self
            .repo
            .save_number_format(wristband_id, &format, self.clock.now_unix_ms())?)
    }

    /// Checks that `quantity` records still fit the number format (stored
    /// or default).
    pub fn check_number_width(
        &self,
        wristband_id: &str,
        category: &str,
        quantity: u32,
    ) -> Result<()> {
        self.number_format_or_default(wristband_id, category)?
            .check_quantity(quantity)
            .map_err(DatasetsError::domain("quantity"))
    }

    /// Replaces the wristband's QR codes with `quantity` new random codes in
    /// `format`. The old codes are retired and never issued again.
    pub fn generate_qr(
        &self,
        wristband_id: &str,
        project_id: &str,
        format: QrFormatDto,
        quantity: u32,
    ) -> Result<()> {
        self.ensure_unlocked(wristband_id, "QR codes")?;
        let format = qr_format(&format)?;
        format
            .check_capacity(quantity)
            .map_err(DatasetsError::domain("qr_format"))?;
        let now = self.clock.now_unix_ms();
        self.repo.atomically(|| {
            self.repo.retire_all(wristband_id, now)?;
            self.repo.delete_records_from(wristband_id, 1)?;
            let codes = self.draw(&format, quantity, "qr_format")?;
            self.repo
                .insert_records(wristband_id, project_id, 1, &codes)?;
            self.repo
                .issue(&codes, wristband_id, project_id, QrSource::Generated, now)?;
            self.repo.save_qr_setup(
                wristband_id,
                &QrSetup {
                    project_id: project_id.to_owned(),
                    source: QrSource::Generated,
                    format: Some(format.clone()),
                },
                now,
            )?;
            Ok(())
        })
    }

    /// A dry run of [`Self::put_codes`]: `rows` are `(row number, raw
    /// cell)`. With `append`, the wristband's own codes count as used.
    pub fn check_codes(
        &self,
        wristband_id: &str,
        project_id: &str,
        rows: Vec<(u32, String)>,
        append: bool,
    ) -> Result<CodeCheckDto> {
        let (rows, skipped) = prepare(rows)?;
        let (check, other) = self.check(wristband_id, project_id, &rows, append)?;
        Ok(check_dto(&check, skipped, other))
    }

    /// Stores imported or typed codes: replaces the wristband's codes (the
    /// old ones are retired), or with `append` adds them after the last
    /// record. Nothing is stored when any row has a problem. Returns the
    /// wristband's new record count.
    pub fn put_codes(
        &self,
        wristband_id: &str,
        project_id: &str,
        rows: Vec<(u32, String)>,
        source: QrSourceDto,
        append: bool,
    ) -> Result<u32> {
        if !append {
            self.ensure_unlocked(wristband_id, "QR codes")?;
        }
        let setup = self.repo.qr_setup(wristband_id)?;
        if append
            && setup
                .as_ref()
                .is_some_and(|s| s.source == QrSource::Generated)
        {
            return Err(DatasetsError::invalid(
                "codes",
                "Generated codes grow with the quantity. Change the quantity in Settings.",
            ));
        }
        let source = match source {
            QrSourceDto::Manual => QrSource::Manual,
            QrSourceDto::Generated | QrSourceDto::Imported => QrSource::Imported,
        };
        let (rows, skipped) = prepare(rows)?;
        let now = self.clock.now_unix_ms();
        self.repo.atomically(|| {
            let (check, other) = self.check(wristband_id, project_id, &rows, append)?;
            if !check.problems.is_empty() {
                return Err(DatasetsError::RowProblems(check_dto(
                    &check, skipped, other,
                )));
            }
            let first = if append {
                self.repo.record_count(wristband_id)? + 1
            } else {
                self.repo.retire_all(wristband_id, now)?;
                self.repo.delete_records_from(wristband_id, 1)?;
                1
            };
            let total = first as usize - 1 + check.codes.len();
            if total > MAX_CODES {
                return Err(DatasetsError::invalid(
                    "codes",
                    "A wristband can have at most 100,000 codes.",
                ));
            }
            self.repo
                .insert_records(wristband_id, project_id, first, &check.codes)?;
            self.repo
                .issue(&check.codes, wristband_id, project_id, source, now)?;
            let kept_source = match (&setup, append) {
                (Some(setup), true) => setup.source,
                _ => source,
            };
            self.repo.save_qr_setup(
                wristband_id,
                &QrSetup {
                    project_id: project_id.to_owned(),
                    source: kept_source,
                    format: None,
                },
                now,
            )?;
            Ok(total as u32)
        })
    }

    /// Follows a quantity change. Generated codes grow at the end or the
    /// records above `quantity` are retired (not while locked). Imported or
    /// typed codes set the quantity themselves, so a different one is
    /// refused. Without codes it does nothing.
    pub fn resize(&self, wristband_id: &str, project_id: &str, quantity: u32) -> Result<()> {
        let Some(setup) = self.repo.qr_setup(wristband_id)? else {
            return Ok(());
        };
        let count = self.repo.record_count(wristband_id)?;
        if quantity == count {
            return Ok(());
        }
        let Some(format) = setup.format.filter(|_| setup.source == QrSource::Generated) else {
            return Err(DatasetsError::invalid(
                "quantity",
                format!(
                    "The quantity follows the imported codes ({count}). Import or add codes to change it."
                ),
            ));
        };
        let now = self.clock.now_unix_ms();
        if quantity < count {
            self.ensure_unlocked(wristband_id, "quantity")?;
            return self.repo.atomically(|| {
                let removed = self.repo.delete_records_from(wristband_id, quantity + 1)?;
                self.repo.retire(wristband_id, &removed, now)?;
                Ok(())
            });
        }
        format
            .check_capacity(quantity)
            .map_err(DatasetsError::domain("quantity"))?;
        self.repo.atomically(|| {
            let codes = self.draw(&format, quantity - count, "quantity")?;
            self.repo
                .insert_records(wristband_id, project_id, count + 1, &codes)?;
            self.repo
                .issue(&codes, wristband_id, project_id, QrSource::Generated, now)?;
            Ok(())
        })
    }

    /// A page of the code list: records `offset + 1` onwards, at most
    /// `limit` (capped at 1,000), of `quantity`.
    pub fn records(
        &self,
        wristband_id: &str,
        category: &str,
        add_ons: AddOnsInput,
        quantity: u32,
        offset: u32,
        limit: u32,
    ) -> Result<RecordsPageDto> {
        let first = offset.saturating_add(1);
        let last = offset.saturating_add(limit.min(PAGE_MAX)).min(quantity);
        let mut rows = Vec::new();
        if first <= last {
            let number = if add_ons.sequential_number {
                Some(self.number_format_or_default(wristband_id, category)?)
            } else {
                None
            };
            let mut codes: HashMap<u32, String> = if add_ons.qr_code {
                self.repo
                    .records(wristband_id, first, last)?
                    .into_iter()
                    .collect()
            } else {
                HashMap::new()
            };
            rows = (first..=last)
                .map(|no| RecordRowDto {
                    no,
                    number: number.as_ref().map(|f| f.text(no)),
                    qr_code: codes.remove(&no),
                })
                .collect();
        }
        Ok(RecordsPageDto {
            total: quantity,
            rows,
        })
    }

    /// The code list as CSV: UTF-8, CRLF, header
    /// `no,sequential_number,qr_code`, an empty column for an add-on that
    /// is off. Code characters never need CSV quoting.
    pub fn codes_csv(
        &self,
        wristband_id: &str,
        category: &str,
        add_ons: AddOnsInput,
        quantity: u32,
    ) -> Result<String> {
        if add_ons.qr_code && self.repo.record_count(wristband_id)? != quantity {
            return Err(DatasetsError::invalid(
                "codes",
                format!("Generate or import all {quantity} QR codes first."),
            ));
        }
        let mut csv = String::from("no,sequential_number,qr_code\r\n");
        let mut offset = 0;
        while offset < quantity {
            let page = self.records(wristband_id, category, add_ons, quantity, offset, PAGE_MAX)?;
            for row in &page.rows {
                csv.push_str(&format!(
                    "{},{},{}\r\n",
                    row.no,
                    row.number.as_deref().unwrap_or(""),
                    row.qr_code.as_deref().unwrap_or("")
                ));
            }
            offset += PAGE_MAX;
        }
        Ok(csv)
    }

    /// Record 1's QR code and number text, for the preview.
    pub fn record_one(
        &self,
        wristband_id: &str,
        category: &str,
        add_ons: AddOnsInput,
    ) -> Result<(Option<String>, Option<String>)> {
        let page = self.records(wristband_id, category, add_ons, 1, 0, 1)?;
        Ok(page
            .rows
            .into_iter()
            .next()
            .map(|row| (row.qr_code, row.number))
            .unwrap_or_default())
    }

    /// Locks the wristband (after export). Locking twice keeps the first
    /// time.
    pub fn lock(&self, wristband_id: &str) -> Result<()> {
        if self.is_locked(wristband_id)? {
            return Ok(());
        }
        let now = self.clock.now_unix_ms();
        Ok(self.repo.set_lock(wristband_id, Some(now), now)?)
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

    /// Forgets the wristband's data: its codes are retired (never issued
    /// again), its formats, records and lock deleted.
    pub fn remove(&self, wristband_id: &str) -> Result<()> {
        let now = self.clock.now_unix_ms();
        self.repo.atomically(|| {
            self.repo.retire_all(wristband_id, now)?;
            self.repo.forget(wristband_id)?;
            Ok(())
        })
    }

    /// How many codes are in use across all projects.
    pub fn issued_count(&self) -> Result<u32> {
        Ok(self.repo.active_count()?)
    }

    fn ensure_unlocked(&self, wristband_id: &str, what: &'static str) -> Result<()> {
        if self.is_locked(wristband_id)? {
            return Err(DatasetsError::Locked { what });
        }
        Ok(())
    }

    fn number_format_or_default(&self, wristband_id: &str, category: &str) -> Result<NumberFormat> {
        Ok(self
            .repo
            .number_format(wristband_id)?
            .unwrap_or_else(|| default_number_format(category)))
    }

    /// `count` codes never issued before, to anyone.
    fn draw(&self, format: &QrFormat, count: u32, field: &'static str) -> Result<Vec<String>> {
        let failure = RefCell::new(None);
        let taken = |code: &str| match self.repo.ever_issued(code) {
            Ok(taken) => taken,
            Err(error) => {
                failure.borrow_mut().get_or_insert(error);
                true
            }
        };
        let result = generate(format, count, &taken, &mut OsRandom::new());
        if let Some(error) = failure.into_inner() {
            return Err(DatasetsError::Storage(error));
        }
        result.map_err(DatasetsError::domain(field))
    }

    /// Checks prepared rows, and counts the usable codes another project
    /// also has.
    fn check(
        &self,
        wristband_id: &str,
        project_id: &str,
        rows: &[(u32, String)],
        append: bool,
    ) -> Result<(CodeCheck, u32)> {
        let failure = RefCell::new(None);
        let except = (!append).then_some(wristband_id);
        let used = |code: &str| match self.repo.used_in_project(project_id, except, code) {
            Ok(used) => used,
            Err(error) => {
                failure.borrow_mut().get_or_insert(error);
                false
            }
        };
        let check = check_codes(rows, &used);
        if let Some(error) = failure.into_inner() {
            return Err(DatasetsError::Storage(error));
        }
        let mut other = 0;
        for code in &check.codes {
            if self.repo.used_in_other_projects(project_id, code)? {
                other += 1;
            }
        }
        Ok((check, other))
    }
}

/// Trims every cell and skips the empty ones; refuses no codes at all and
/// more than 100,000.
fn prepare(rows: Vec<(u32, String)>) -> Result<(Vec<(u32, String)>, u32)> {
    let mut kept = Vec::with_capacity(rows.len());
    let mut skipped = 0;
    for (row, cell) in rows {
        let code = cell.trim();
        if code.is_empty() {
            skipped += 1;
        } else {
            kept.push((row, code.to_owned()));
        }
    }
    if kept.is_empty() {
        return Err(DatasetsError::invalid(
            "codes",
            "The file has no codes in that column.",
        ));
    }
    if kept.len() > MAX_CODES {
        return Err(DatasetsError::invalid(
            "codes",
            "A file can hold at most 100,000 codes.",
        ));
    }
    Ok((kept, skipped))
}

fn check_dto(check: &CodeCheck, skipped: u32, other: u32) -> CodeCheckDto {
    CodeCheckDto {
        code_count: check.codes.len() as u32,
        skipped_empty: skipped,
        problems: check
            .problems
            .iter()
            .map(|problem| RowProblemDto {
                reason: problem.reason.text(),
                rows: problem.rows.iter().take(LISTED_ROWS).copied().collect(),
                more: problem.rows.len().saturating_sub(LISTED_ROWS) as u32,
            })
            .collect(),
        other_project_count: other,
    }
}

fn qr_format(dto: &QrFormatDto) -> Result<QrFormat> {
    let charset = match dto.charset {
        QrCharsetDto::Hex => QrCharset::Hex,
        QrCharsetDto::Digits => QrCharset::Digits,
        QrCharsetDto::Alphanumeric => QrCharset::Alphanumeric,
    };
    QrFormat::new(&dto.prefix, charset, dto.length).map_err(DatasetsError::domain("qr_format"))
}

fn qr_format_dto(format: &QrFormat) -> QrFormatDto {
    QrFormatDto {
        prefix: format.prefix.clone(),
        charset: match format.charset {
            QrCharset::Hex => QrCharsetDto::Hex,
            QrCharset::Digits => QrCharsetDto::Digits,
            QrCharset::Alphanumeric => QrCharsetDto::Alphanumeric,
        },
        length: format.length,
    }
}

fn number_format_dto(format: &NumberFormat) -> NumberFormatDto {
    NumberFormatDto {
        prefix: format.prefix.clone(),
        digits: format.digits,
        start: format.start,
    }
}

fn source_dto(source: QrSource) -> QrSourceDto {
    match source {
        QrSource::Generated => QrSourceDto::Generated,
        QrSource::Imported => QrSourceDto::Imported,
        QrSource::Manual => QrSourceDto::Manual,
    }
}
