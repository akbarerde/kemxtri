//! Project files: one project, with everything needed to reprint it, in a
//! `.kemxtri` zip and back.
//!
//! A file holds `project.json` (app, version, time, schema, project),
//! `project.db` (a database with the current schema and only this
//! project's rows) and `assets/<sha256>.<ext>`. Rows move table by table
//! with `ATTACH`; each module lists its tables in `portable_tables()`, so
//! nothing here knows a module's columns.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use kemxtri_dataset::Datasets;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::message::Message;
use kemxtri_kernel::portable::{OnImport, Owner};
use kemxtri_project_file::{
    APP_NAME, DB_ENTRY, MANIFEST, Manifest, attach, columns, copy_rows, delete_rows, placeholders,
    snapshot as project_snapshot, tables,
};
use kemxtri_projects::{Projects, ProjectsError};
use rusqlite::Connection;
use serde::Serialize;
use zip::ZipArchive;

use crate::db::{DbError, all_migrations, applied_migrations, ensure_not_newer, migrate};
use crate::error::CommandError;
use crate::server_link::{self, Link};
use crate::startup;
use crate::state::AppState;
use crate::workflows::backup::{
    MAX_DB_BYTES, Scratch, add_missing_assets, claim_generation, copy_limited, file_error,
};
use crate::workflows::stock::sync_reservation;

/// Detaches the database `alias`, logging when that fails.
fn detach(conn: &Connection, alias: &str) {
    if let Err(error) = kemxtri_project_file::detach(conn, alias) {
        startup::log(&format!("Couldn't detach {alias}: {error}"));
    }
}

/// A written project file.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileDto {
    pub path: String,
    pub size_bytes: f64,
}

/// What a project file holds, read before importing it.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectFileSummaryDto {
    pub project_id: String,
    pub name: String,
    pub wristbands: u32,
    /// When the file was written (Unix ms).
    pub created_at_ms: f64,
    /// The KEMXTRI Console version that wrote it.
    pub version: String,
    /// A project with the same ID is already on this PC.
    pub exists: bool,
    /// That project's name on this PC (it may have been renamed here).
    pub existing_name: Option<String>,
}

/// The result of an import.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportedProjectDto {
    pub project_id: String,
    /// Active codes of the project also issued to another project here.
    pub shared_codes: u32,
}

/// Writes project `project_id` to `target`.
pub fn export(
    state: &AppState,
    project_id: &str,
    target: &Path,
) -> Result<ProjectFileDto, CommandError> {
    export_checked(state, project_id, target, |_| Ok(()))
}

pub(crate) fn export_checked(
    state: &AppState,
    project_id: &str,
    target: &Path,
    check: impl FnOnce(&Connection) -> Result<(), CommandError>,
) -> Result<ProjectFileDto, CommandError> {
    let scratch = Scratch::new(&state.data_dir)?;
    let snapshot = {
        let conn = state.lock_db()?;
        check(&conn)?;
        project_snapshot(
            &conn,
            &state.assets_dir,
            project_id,
            scratch.path(),
            env!("CARGO_PKG_VERSION"),
        )?
    };
    for name in snapshot.write(&state.assets_dir, target)? {
        startup::log(&format!(
            "Project export: artwork file {name} is missing; skipped"
        ));
    }
    startup::log(&format!(
        "Project exported: {} to {}",
        snapshot.manifest.project.name,
        target.display()
    ));
    let size = fs::metadata(target).map_err(file_error)?.len();
    Ok(ProjectFileDto {
        path: target.display().to_string(),
        size_bytes: size as f64,
    })
}

/// Checks `path` and says what it holds and whether the project is here.
pub fn inspect(state: &AppState, path: &Path) -> Result<ProjectFileSummaryDto, CommandError> {
    let opened = open_file(state, path)?;
    let existing_name = {
        let conn = state.lock_db()?;
        project_name(&conn, &opened.manifest.project.id)?
    };
    Ok(ProjectFileSummaryDto {
        project_id: opened.manifest.project.id,
        name: opened.manifest.project.name,
        wristbands: opened.wristbands.len() as u32,
        created_at_ms: opened.manifest.created_at_ms as f64,
        version: opened.manifest.version,
        exists: existing_name.is_some(),
        existing_name,
    })
}

/// Imports the project in `path`. A project already here (same ID) is
/// replaced only with `replace`. Rows go in within one transaction.
pub fn import(
    state: &AppState,
    path: &Path,
    replace: bool,
) -> Result<ImportedProjectDto, CommandError> {
    let imported = import_with(state, path, replace, true)?;
    // A project file makes (or remakes) a project of this PC's own.
    let conn = state.lock_db()?;
    crate::sync::projects::mark_own(&conn, &imported.project_id)?;
    Ok(imported)
}

/// [`import`]. `facts` is whether the server hears about the project's
/// wristbands: a read-only view of someone else's project must not tell it
/// anything.
pub fn import_with(
    state: &AppState,
    path: &Path,
    replace: bool,
    facts: bool,
) -> Result<ImportedProjectDto, CommandError> {
    let _slot = claim_generation(state, Message::new("error.importWhileGenerating"))?;
    let mut opened = open_file(state, path)?;
    let project_id = opened.manifest.project.id.clone();
    let name = opened.manifest.project.name.clone();

    // Artwork files first: adding files never harms other projects.
    add_missing_assets(&mut opened.archive, &state.assets_dir, not_a_project)?;

    let conn = state.lock_db()?;
    let projects = Projects::new(&conn, &SystemClock);
    let existing: Option<Vec<String>> = match projects.get_project(&project_id) {
        Ok(_) => Some(
            projects
                .list_wristbands(Some(&project_id))?
                .into_iter()
                .map(|w| w.id)
                .collect(),
        ),
        Err(ProjectsError::NotFound { .. }) => None,
        Err(error) => return Err(error.into()),
    };
    if existing.is_some() && !replace {
        return Err(CommandError::conflict(
            "file",
            Message::new("error.projectOnPc").with("name", name.as_str()),
        ));
    }
    server_link::guard_publications(&conn, None, &project_id)?;
    // A wristband of the file living in another project here means the
    // file was not made from this project: importing would take it over.
    for id in &opened.wristbands {
        match projects.get_wristband(id) {
            Ok(here) if here.project_id != project_id => {
                return Err(CommandError::conflict(
                    "file",
                    Message::new("error.wristbandsElsewhere"),
                ));
            }
            Ok(_) | Err(ProjectsError::NotFound { .. }) => {}
            Err(error) => return Err(error.into()),
        }
    }
    // Rows under the incoming wristband IDs are this project's: what a
    // delete left behind (retired codes, export runs) or the copy being
    // replaced. They go, then the file's rows come in.
    let mut cleared = opened.wristbands.clone();
    for id in existing.iter().flatten() {
        if !cleared.contains(id) {
            cleared.push(id.clone());
        }
    }
    attach(&conn, &opened.db, "src")?;
    let imported = (|| -> Result<(), CommandError> {
        let tx = conn.unchecked_transaction().map_err(DbError::from)?;
        server_link::replace_delete_intents(
            &tx,
            [project_id.as_str()].into(),
            opened.wristbands.iter().map(String::as_str).collect(),
        )?;
        let mut reactivations = conn.prepare(
            "SELECT incoming.code FROM src.dataset_issued_codes AS incoming
             WHERE incoming.wristband_id = ?1 AND incoming.status = 'active'
             AND NOT EXISTS (
               SELECT 1 FROM main.dataset_issued_codes AS current
               WHERE current.wristband_id = incoming.wristband_id
                 AND current.code = incoming.code AND current.status = 'active'
             )",
        )?;
        for id in &opened.wristbands {
            let codes = reactivations
                .query_map([id], |row| row.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let codes: Vec<_> = codes.iter().map(String::as_str).collect();
            super::codes::guard_reactivation(&conn, id, &codes)?;
        }
        // Remove only wristbands that the incoming file actually drops.
        // Facts recompute the reservation for wristbands still in the file.
        if facts {
            let link = Link::open(state).ok();
            for id in existing
                .iter()
                .flatten()
                .filter(|id| !opened.wristbands.contains(id))
            {
                server_link::queue_paired_delete(&conn, id, &project_id, link.as_ref())?;
            }
        }
        // Codes issued here stay registered: retired first, then the
        // file's entries (merged) bring back the ones it holds.
        let datasets = Datasets::new(&conn, &SystemClock);
        for id in &cleared {
            datasets.remove(id)?;
        }
        let tables = tables();
        for table in tables.iter().rev() {
            if table.on_import == OnImport::Merge {
                continue;
            }
            let keys = match table.owner {
                Owner::Project => std::slice::from_ref(&project_id),
                Owner::Wristband => cleared.as_slice(),
            };
            delete_rows(&conn, table, keys)?;
        }
        for table in &tables {
            let keys = match table.owner {
                Owner::Project => std::slice::from_ref(&project_id),
                Owner::Wristband => opened.wristbands.as_slice(),
            };
            copy_rows(&conn, "src", "main", table, keys)?;
        }
        // The file's wristbands reserve what they still need to print here.
        if facts {
            for id in &opened.wristbands {
                sync_reservation(&conn, id)?;
            }
        }
        tx.commit().map_err(DbError::from)?;
        Ok(())
    })();
    detach(&conn, "src");
    imported.map_err(|error| {
        startup::log(&format!(
            "Project import of {} failed: {error}",
            path.display()
        ));
        error
    })?;

    let shared_codes =
        Datasets::new(&conn, &SystemClock).codes_issued_elsewhere(&opened.wristbands)?;
    startup::log(&format!(
        "Project imported: {name} from {}{}; {shared_codes} shared codes",
        path.display(),
        if existing.is_some() {
            " (replaced)"
        } else {
            ""
        }
    ));
    Ok(ImportedProjectDto {
        project_id,
        shared_codes,
    })
}

/// Copies the project's rows under new IDs (its artwork files are shared, not
/// copied) as a project called `name`; returns the new project's ID. Run it in
/// a transaction.
pub fn duplicate(conn: &Connection, project_id: &str, name: &str) -> Result<String, CommandError> {
    let projects = Projects::new(conn, &SystemClock);
    projects.get_project(project_id)?;
    let wristbands: Vec<String> = projects
        .list_wristbands(Some(project_id))?
        .into_iter()
        .map(|w| w.id)
        .collect();
    let new_project = uuid::Uuid::now_v7().to_string();
    conn.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS idmap (old TEXT PRIMARY KEY NOT NULL, new TEXT NOT NULL);
         DELETE FROM idmap;",
    )
    .map_err(DbError::from)?;
    let mut insert = conn
        .prepare("INSERT INTO idmap (old, new) VALUES (?1, ?2)")
        .map_err(DbError::from)?;
    insert
        .execute([project_id, new_project.as_str()])
        .map_err(DbError::from)?;
    for id in &wristbands {
        insert
            .execute([id.as_str(), uuid::Uuid::now_v7().to_string().as_str()])
            .map_err(DbError::from)?;
    }
    drop(insert);
    for table in tables() {
        let keys = match table.owner {
            Owner::Project => vec![project_id.to_owned()],
            Owner::Wristband => wristbands.clone(),
        };
        if keys.is_empty() {
            continue;
        }
        let columns = columns(conn, "main", table.table)?;
        let select: Vec<String> = columns
            .iter()
            .map(|column| {
                let mapped = format!("(SELECT new FROM idmap WHERE old = src.\"{column}\")");
                match (table.table, column.as_str()) {
                    (_, "wristband_id" | "project_id") => mapped,
                    ("projects_projects" | "projects_wristbands", "id") => mapped,
                    ("projects_projects", "name") => "?".to_owned(),
                    ("export_runs", "id") => "lower(hex(randomblob(16)))".to_owned(),
                    _ => format!("src.\"{column}\""),
                }
            })
            .collect();
        let list = columns
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "INSERT INTO \"{t}\" ({list}) SELECT {select} FROM \"{t}\" AS src WHERE src.\"{k}\" IN ({p})",
            t = table.table,
            select = select.join(", "),
            k = table.key,
            p = placeholders(keys.len()),
        );
        let mut values: Vec<String> = Vec::new();
        if table.table == "projects_projects" {
            values.push(name.to_owned());
        }
        values.extend(keys);
        conn.execute(&sql, rusqlite::params_from_iter(values))
            .map_err(DbError::from)?;
    }
    conn.execute("DELETE FROM idmap", [])
        .map_err(DbError::from)?;
    Ok(new_project)
}

/// A project file opened and checked, its database extracted and migrated.
struct Opened {
    manifest: Manifest,
    archive: ZipArchive<File>,
    db: PathBuf,
    wristbands: Vec<String>,
    /// Removed (with the extracted database) when this is dropped.
    _scratch: Scratch,
}

fn open_file(state: &AppState, path: &Path) -> Result<Opened, CommandError> {
    let file = File::open(path).map_err(|error| {
        CommandError::validation(
            "file",
            Message::new("error.backup.cantOpen").with("detail", error.to_string()),
        )
    })?;
    let mut archive = ZipArchive::new(file).map_err(|_| not_a_project())?;
    let manifest: Manifest = {
        let entry = archive.by_name(MANIFEST).map_err(|_| not_a_project())?;
        serde_json::from_reader(entry.take(1024 * 1024)).map_err(|_| not_a_project())?
    };
    if manifest.app != APP_NAME {
        return Err(not_a_project());
    }
    let modules = all_migrations();
    let known = |module: &str, version: u32| {
        modules
            .iter()
            .any(|m| m.module == module && version as usize <= m.steps.len())
    };
    if !manifest.schema.iter().all(|(m, v)| known(m, *v)) {
        return Err(newer_project());
    }

    let scratch = Scratch::new(&state.data_dir)?;
    let db = scratch.path().join(DB_ENTRY);
    {
        let mut entry = archive.by_name(DB_ENTRY).map_err(|_| not_a_project())?;
        let mut out = File::create(&db).map_err(file_error)?;
        if !copy_limited(&mut entry, &mut out, MAX_DB_BYTES).map_err(|_| not_a_project())? {
            return Err(not_a_project());
        }
    }
    let wristbands = {
        let mut conn = Connection::open(&db).map_err(|_| not_a_project())?;
        let applied = applied_migrations(&conn).map_err(|_| not_a_project())?;
        if !applied.iter().any(|m| m.module == "system") {
            return Err(not_a_project());
        }
        match ensure_not_newer(&conn, &modules) {
            Ok(()) => {}
            Err(DbError::NewerData) => return Err(newer_project()),
            Err(_) => return Err(not_a_project()),
        }
        // An older file gets this version's tables, like a backup.
        migrate(&mut conn, &modules, &SystemClock).map_err(|_| not_a_project())?;
        let projects = Projects::new(&conn, &SystemClock);
        let listed = projects.list_projects().map_err(|_| not_a_project())?;
        match listed.as_slice() {
            [only] if only.id == manifest.project.id => {}
            _ => return Err(not_a_project()),
        }
        projects
            .list_wristbands(Some(&manifest.project.id))
            .map_err(|_| not_a_project())?
            .into_iter()
            .map(|w| w.id)
            .collect()
    };
    Ok(Opened {
        manifest,
        archive,
        db,
        wristbands,
        _scratch: scratch,
    })
}

/// The name of project `id` on this PC, if it is here.
fn project_name(conn: &Connection, id: &str) -> Result<Option<String>, CommandError> {
    match Projects::new(conn, &SystemClock).get_project(id) {
        Ok(project) => Ok(Some(project.name)),
        Err(ProjectsError::NotFound { .. }) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn not_a_project() -> CommandError {
    CommandError::validation("file", Message::new("error.notAProject"))
}

fn newer_project() -> CommandError {
    CommandError::validation("file", Message::new("error.newerProject"))
}
