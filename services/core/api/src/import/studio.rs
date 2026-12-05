//! The studio directory and every project's first bundle, from Studio's own
//! SQLite tables and artwork files.
//!
//! Building the bundles needs the artwork files, and they live outside the
//! database: [`prepare`] builds every bundle with `kemxtri-project-file`
//! (the code Studio uses for its own check-ins) before the PostgreSQL
//! transaction opens, and refuses with the list of missing files when any
//! artwork is absent, so a project never imports without its artwork.
//! [`import_studio`] then moves the bundles into the file store and writes
//! the directory rows inside the transaction.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use kemxtri_export::Exports;
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Tx};
use kemxtri_project_file::db::{DbError, all_migrations, migrate};
use kemxtri_project_file::{self as project_file, ExportError};
use kemxtri_studio_directory::{
    BundleRow, ExportRunRow, ProjectRow, StudioDirectory, WristbandRow,
};
use rusqlite::{Connection, OpenFlags, backup::Backup};
use sha2::{Digest, Sha256};

use super::{ImportCount, ImportError, Skipped};

pub(super) const TABLES: &[(&str, &str)] = &[
    ("studio.projects", "TRUE"),
    ("studio.wristbands", "TRUE"),
    ("studio.export_runs", "TRUE"),
    ("studio.bundles", "TRUE"),
];

/// The project ids the server accepts (see `rpc::bundles`).
fn is_project_id(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// One project's bundle, built and waiting for the transaction.
pub(super) struct Built {
    pub project_id: String,
    pub file: PathBuf,
    pub sha256: String,
    pub size: u64,
    /// The artwork files the bundle holds.
    pub assets: Vec<String>,
    /// Rows per portable table the bundle carries.
    pub rows: BTreeMap<&'static str, u64>,
}

/// Everything the transaction needs from the Studio module.
pub(super) struct Plan {
    /// A migrated copy of the source: the Studio modules at this build's
    /// schema, whatever version the copy was saved at.
    pub work: Connection,
    pub work_path: PathBuf,
    pub bundles: Vec<Built>,
    // Drop the SQLite connection before removing its directory on Windows.
    _scratch: tempfile::TempDir,
}

fn io(error: std::io::Error) -> ImportError {
    ImportError::Refused(format!("File error: {error}"))
}

fn db(error: DbError) -> ImportError {
    ImportError::Refused(match error {
        DbError::NewerData => {
            "The copy was saved by a newer KEMXTRI Studio than this server knows.".into()
        }
        other => format!("Studio database error: {other}"),
    })
}

fn export(error: ExportError) -> ImportError {
    ImportError::Refused(format!("Building a project bundle failed: {error}"))
}

pub(super) fn sha256_of(path: &Path) -> Result<(String, u64), ImportError> {
    let mut file = File::open(path).map_err(io)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut size = 0_u64;
    loop {
        let read = file.read(&mut buffer).map_err(io)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        size += read as u64;
    }
    Ok((hex::encode(hash.finalize()), size))
}

/// Builds every project's bundle from the copy at `sqlite`.
///
/// Refuses (naming the files) when an artwork file is missing from
/// `assets`, or does not hold the content its name (its SHA-256) says.
pub(super) fn prepare(sqlite: &Path, assets: Option<&Path>) -> Result<Plan, ImportError> {
    let scratch = tempfile::Builder::new()
        .prefix("kemxtri-import-studio-")
        .tempdir()
        .map_err(io)?;
    let work_path = scratch.path().join("work.db");
    {
        let src = Connection::open_with_flags(sqlite, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut work = Connection::open(&work_path)?;
        let backup = Backup::new(&src, &mut work)?;
        backup.run_to_completion(256, std::time::Duration::ZERO, None)?;
    }
    let mut work = Connection::open(&work_path)?;
    migrate(&mut work, &all_migrations(), &SystemClock).map_err(db)?;

    let projects: Vec<(String, String)> = {
        let mut statement =
            work.prepare("SELECT id, name FROM projects_projects ORDER BY created_at_ms, id")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?
    };
    // An absent folder reads as "every artwork file is missing".
    let assets_dir = assets.map_or_else(|| scratch.path().join("no-assets"), Path::to_path_buf);
    let mut bundles = Vec::new();
    let mut missing = Vec::new();
    for (index, (project_id, name)) in projects.into_iter().enumerate() {
        if !is_project_id(&project_id) {
            return Err(ImportError::Refused(format!(
                "Project “{name}” has an id the server cannot store ({project_id})."
            )));
        }
        let folder = scratch.path().join(format!("p{index}"));
        fs::create_dir_all(&folder).map_err(io)?;
        let snapshot = project_file::snapshot(
            &work,
            &assets_dir,
            &project_id,
            &folder,
            env!("CARGO_PKG_VERSION"),
        )
        .map_err(export)?;
        for asset in snapshot.assets() {
            let path = assets_dir.join(asset);
            if !path.is_file() {
                missing.push(format!("{asset} (project “{name}”)"));
            } else if let Some(sha) = asset.split('.').next() {
                // Artwork files are named by the SHA-256 of their content.
                if sha256_of(&path)?.0 != sha {
                    missing.push(format!("{asset} differs from its name (project “{name}”)"));
                }
            }
        }
        let file = scratch.path().join(format!("{project_id}.kemxtri"));
        if !missing.is_empty() {
            continue;
        }
        let omitted = snapshot.write(&assets_dir, &file).map_err(export)?;
        if !omitted.is_empty() {
            missing.extend(omitted);
            continue;
        }
        let (sha256, size) = sha256_of(&file)?;
        let rows = bundled_rows(snapshot.database())?;
        bundles.push(Built {
            project_id,
            file,
            sha256,
            size,
            assets: snapshot.assets().to_vec(),
            rows,
        });
    }
    if !missing.is_empty() {
        let shown: Vec<_> = missing.iter().take(10).cloned().collect();
        let more = missing.len() - shown.len();
        let hint = if assets.is_none() {
            "Pass the folder with --assets <folder> (a copy of the app's assets folder)."
        } else {
            "Check that --assets points at the copy of the app's assets folder."
        };
        return Err(ImportError::Refused(format!(
            "The Studio import is stopped: {} artwork file(s) are missing or damaged, so the \
             projects would lose their artwork. {hint}\n  {}{}",
            missing.len(),
            shown.join("\n  "),
            if more > 0 {
                format!("\n  … and {more} more")
            } else {
                String::new()
            }
        )));
    }
    Ok(Plan {
        _scratch: scratch,
        work,
        work_path,
        bundles,
    })
}

/// Rows per portable table in a bundle's database.
fn bundled_rows(database: &Path) -> Result<BTreeMap<&'static str, u64>, ImportError> {
    let conn = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut rows = BTreeMap::new();
    for table in project_file::tables() {
        let count: i64 = conn.query_row(
            &format!("SELECT COUNT(*) FROM \"{}\"", table.table),
            [],
            |r| r.get(0),
        )?;
        rows.insert(table.table, count as u64);
    }
    Ok(rows)
}

/// Writes the directory rows and installs each bundle in the file store.
/// Files this call created are pushed to `written`, so a failed import can
/// remove them again.
pub(super) fn import_studio(
    plan: &Plan,
    tx: &Tx<'_>,
    audit: &Audit,
    files_dir: &Path,
    written: &Mutex<Vec<String>>,
) -> Result<ImportCount, ImportError> {
    let src = &plan.work;
    let directory = StudioDirectory::new(tx, audit);
    let mut projects = 0;
    let mut statement = src.prepare(
        "SELECT id, name, updated_at_ms FROM projects_projects ORDER BY created_at_ms, id",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        directory.upsert_project(&ProjectRow {
            id: row.get(0)?,
            name: row.get(1)?,
            // Not filled by the import (the Sales Order -> project link is
            // `sales.orders.project_id`); nothing on the server reads these yet.
            customer_id: None,
            sales_order_id: None,
            status: "active".into(),
            updated_at_ms: row.get(2)?,
        })?;
        projects += 1;
    }

    let mut wristbands = 0;
    let exports = Exports::new(src, &SystemClock);
    let mut statement = src.prepare(
        "SELECT id, project_id, name, material, quantity, status, updated_at_ms,
            EXISTS (SELECT 1 FROM dataset_locks
                    WHERE wristband_id = projects_wristbands.id AND exported = 1),
            (SELECT COUNT(*) FROM dataset_issued_codes
             WHERE wristband_id = projects_wristbands.id AND status = 'active')
         FROM projects_wristbands ORDER BY created_at_ms, id",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let export_locked: bool = row.get(7)?;
        // Read exactly as Generate's plan reads it: what was printed holds
        // only while the wristband stays locked.
        let printed_last_row = if export_locked {
            exports
                .last_printed(&id)
                .map_err(|error| ImportError::Refused(error.to_string()))?
                .map(|run| run.last_row)
        } else {
            None
        };
        directory.upsert_wristband(&WristbandRow {
            id,
            project_id: row.get(1)?,
            name: row.get(2)?,
            material: row.get(3)?,
            quantity: row.get(4)?,
            printed_last_row,
            export_locked,
            status: row.get(5)?,
            issued_codes: row.get(8)?,
            updated_at_ms: row.get(6)?,
        })?;
        wristbands += 1;
    }

    // A run of a wristband that no longer exists has nowhere to show: the
    // server forgets a wristband's runs when it is deleted.
    let mut runs = 0;
    let mut orphan_runs = 0;
    let mut statement = src.prepare(
        "SELECT id, wristband_id, project_id, scope, first_row, last_row, first_sheet,
            last_sheet, generated_at_ms,
            EXISTS (SELECT 1 FROM projects_wristbands w WHERE w.id = export_runs.wristband_id)
         FROM export_runs ORDER BY generated_at_ms, id",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if !row.get::<_, bool>(9)? {
            orphan_runs += 1;
            continue;
        }
        if !directory.upsert_export_run(&ExportRunRow {
            id: row.get(0)?,
            wristband_id: row.get(1)?,
            project_id: row.get(2)?,
            scope: row.get(3)?,
            first_row: row.get(4)?,
            last_row: row.get(5)?,
            first_sheet: row.get(6)?,
            last_sheet: row.get(7)?,
            generated_at_ms: row.get(8)?,
        })? {
            return Err(ImportError::Refused(
                "An export run already belongs to a different wristband.".into(),
            ));
        }
        runs += 1;
    }

    // Each project's first bundle: version 1, checked in by the import, held
    // by nobody.
    let dir = files_dir.join("bundles");
    fs::create_dir_all(&dir).map_err(io)?;
    let now = SystemClock.now_unix_ms();
    let mut bundles = 0;
    for built in &plan.bundles {
        crate::bundle_store::lock(tx, &built.sha256)?;
        let target = dir.join(format!("{}.kemxtri", built.sha256));
        if !target.exists() {
            let partial = dir.join(format!(".part-{}", uuid::Uuid::now_v7()));
            let install =
                fs::copy(&built.file, &partial).and_then(|_| fs::rename(&partial, &target));
            if let Err(error) = install {
                let _ = fs::remove_file(partial);
                return Err(io(error));
            }
            written
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(built.sha256.clone());
        }
        directory.insert_bundle(&BundleRow {
            project_id: built.project_id.clone(),
            version: 1,
            sha256: built.sha256.clone(),
            size: built.size as i64,
            created_by: audit.user_id.clone(),
            created_at_ms: now,
        })?;
        bundles += 1;
    }
    let mut skipped = Vec::new();
    if orphan_runs > 0 {
        skipped.push(Skipped {
            what: "export_runs".into(),
            rows: orphan_runs,
            reason: "the wristband of the run no longer exists".into(),
        });
    }
    Ok(ImportCount {
        module: "studio",
        tables: vec![
            ("projects", projects),
            ("wristbands", wristbands),
            ("export_runs", runs),
            ("bundles", bundles),
        ],
        skipped,
    })
}
