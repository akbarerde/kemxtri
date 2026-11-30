//! Project files: one project, with everything needed to reprint it, in a
//! `.kemxtri` zip and back.
//!
//! A file holds `project.json` (app, version, time, schema, project),
//! `project.db` (a database with the current schema and only this
//! project's rows) and `assets/<sha256>.<ext>`. Rows move table by table
//! with `ATTACH`; each module lists its tables in `portable_tables()`, so
//! nothing here knows a module's columns.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use kemxtri_artwork::{ArtworkKindDto, Artworks};
use kemxtri_dataset::Datasets;
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_kernel::message::Message;
use kemxtri_kernel::portable::{OnImport, Owner, PortableTable};
use kemxtri_projects::{Projects, ProjectsError};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::db::{DbError, all_migrations, applied_migrations, ensure_not_newer, migrate};
use crate::error::CommandError;
use crate::startup;
use crate::state::AppState;
use crate::workflows::backup::{
    MAX_DB_BYTES, Scratch, add_missing_assets, claim_generation, copy_limited, file_error,
};
use crate::workflows::stock::{release_reservation, sync_reservation};

const APP_NAME: &str = "KEMXTRI Console";
const MANIFEST: &str = "project.json";
const DB_ENTRY: &str = "project.db";
const ASSETS_PREFIX: &str = "assets/";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    app: String,
    version: String,
    created_at_ms: i64,
    schema: BTreeMap<String, u32>,
    project: ManifestProject,
    wristbands: u32,
}

#[derive(Serialize, Deserialize)]
struct ManifestProject {
    id: String,
    name: String,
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

/// Every module's per-project tables, in insert order.
fn tables() -> Vec<PortableTable> {
    [
        kemxtri_projects::portable_tables(),
        kemxtri_artwork::portable_tables(),
        kemxtri_dataset::portable_tables(),
        kemxtri_merge::portable_tables(),
        kemxtri_export::portable_tables(),
    ]
    .concat()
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
    let file_db = scratch.path().join(DB_ENTRY);
    {
        let mut file_conn = Connection::open(&file_db).map_err(DbError::from)?;
        migrate(&mut file_conn, &all_migrations(), &SystemClock)?;
    }

    let (manifest, assets) = {
        let conn = state.lock_db()?;
        check(&conn)?;
        let projects = Projects::new(&conn, &SystemClock);
        let project = projects.get_project(project_id)?;
        let wristbands: Vec<String> = projects
            .list_wristbands(Some(project_id))?
            .into_iter()
            .map(|w| w.id)
            .collect();
        let assets = asset_names(&conn, &state.assets_dir, &wristbands)?;
        let schema = applied_migrations(&conn)?
            .into_iter()
            .map(|m| (m.module, m.version))
            .collect();

        attach(&conn, &file_db, "file")?;
        let copied = (|| -> Result<(), CommandError> {
            for table in tables() {
                let keys = match table.owner {
                    Owner::Project => std::slice::from_ref(&project.id),
                    Owner::Wristband => wristbands.as_slice(),
                };
                copy_rows(&conn, "main", "file", &table, keys)?;
            }
            Ok(())
        })();
        detach(&conn, "file");
        copied?;

        let manifest = Manifest {
            app: APP_NAME.into(),
            version: env!("CARGO_PKG_VERSION").into(),
            created_at_ms: SystemClock.now_unix_ms(),
            schema,
            project: ManifestProject {
                id: project.id.clone(),
                name: project.name.clone(),
            },
            wristbands: wristbands.len() as u32,
        };
        (manifest, assets)
    };

    let mut files = Vec::new();
    for name in assets {
        let path = state.assets_dir.join(&name);
        if path.is_file() {
            files.push((name, path));
        } else {
            startup::log(&format!(
                "Project export: artwork file {name} is missing; skipped"
            ));
        }
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(file_error)?;
    }
    let mut partial_name = target.file_name().unwrap_or_default().to_os_string();
    partial_name.push(".partial");
    let partial = target.with_file_name(partial_name);
    let written = zip_project(&partial, &manifest, &file_db, &files)
        .and_then(|()| fs::rename(&partial, target).map_err(file_error));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written?;
    startup::log(&format!(
        "Project exported: {} to {}",
        manifest.project.name,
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
        // Replacing counts as deleting those wristbands here: their
        // reservations end, and the file's wristbands reserve below.
        if facts {
            for id in &cleared {
                release_reservation(&conn, id)?;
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

/// Asset file names of the wristbands' artwork.
fn asset_names(
    conn: &Connection,
    assets_dir: &Path,
    wristbands: &[String],
) -> Result<Vec<String>, CommandError> {
    let artworks = Artworks::new(conn, &SystemClock, assets_dir);
    let mut names = Vec::new();
    for id in wristbands {
        if let Some(artwork) = artworks.get(id)? {
            let extension = match artwork.kind {
                ArtworkKindDto::Pdf => "pdf",
                ArtworkKindDto::Png => "png",
                ArtworkKindDto::Jpeg => "jpg",
            };
            let name = format!("{}.{extension}", artwork.sha256);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    Ok(names)
}

fn attach(conn: &Connection, path: &Path, alias: &str) -> Result<(), CommandError> {
    conn.execute(
        &format!("ATTACH DATABASE ?1 AS {alias}"),
        [path.to_string_lossy()],
    )
    .map_err(DbError::from)?;
    Ok(())
}

fn detach(conn: &Connection, alias: &str) {
    if let Err(error) = conn.execute(&format!("DETACH DATABASE {alias}"), []) {
        startup::log(&format!("Couldn't detach {alias}: {error}"));
    }
}

/// The table's columns in `schema`, without a rowid alias (a lone INTEGER
/// primary key), which the destination numbers itself.
fn columns(conn: &Connection, schema: &str, table: &str) -> Result<Vec<String>, CommandError> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA {schema}.table_info(\"{table}\")"))
        .map_err(DbError::from)?;
    let rows: Vec<(String, String, i64)> = stmt
        .query_map([], |r| Ok((r.get(1)?, r.get(2)?, r.get(5)?)))
        .map_err(DbError::from)?
        .collect::<Result<_, _>>()
        .map_err(DbError::from)?;
    let key_count = rows.iter().filter(|(_, _, pk)| *pk > 0).count();
    Ok(rows
        .into_iter()
        .filter(|(_, kind, pk)| {
            !(key_count == 1 && *pk == 1 && kind.eq_ignore_ascii_case("INTEGER"))
        })
        .map(|(name, _, _)| name)
        .collect())
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// Copies `table`'s rows whose key is in `keys` from `from` to `to`; a
/// merged table overwrites rows with the same primary key.
fn copy_rows(
    conn: &Connection,
    from: &str,
    to: &str,
    table: &PortableTable,
    keys: &[String],
) -> Result<(), CommandError> {
    if keys.is_empty() {
        return Ok(());
    }
    let list = columns(conn, "main", table.table)?
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "{verb} INTO {to}.\"{t}\" ({list}) SELECT {list} FROM {from}.\"{t}\" WHERE \"{k}\" IN ({p})",
        verb = match table.on_import {
            OnImport::Replace => "INSERT",
            OnImport::Merge => "INSERT OR REPLACE",
        },
        t = table.table,
        k = table.key,
        p = placeholders(keys.len()),
    );
    conn.execute(&sql, rusqlite::params_from_iter(keys))
        .map_err(DbError::from)?;
    Ok(())
}

/// Deletes `table`'s rows in the live database whose key is in `keys`.
fn delete_rows(
    conn: &Connection,
    table: &PortableTable,
    keys: &[String],
) -> Result<(), CommandError> {
    if keys.is_empty() {
        return Ok(());
    }
    let sql = format!(
        "DELETE FROM main.\"{t}\" WHERE \"{k}\" IN ({p})",
        t = table.table,
        k = table.key,
        p = placeholders(keys.len()),
    );
    conn.execute(&sql, rusqlite::params_from_iter(keys))
        .map_err(DbError::from)?;
    Ok(())
}

fn zip_project(
    to: &Path,
    manifest: &Manifest,
    db: &Path,
    assets: &[(String, PathBuf)],
) -> Result<(), CommandError> {
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);
    let mut zip = ZipWriter::new(File::create(to).map_err(file_error)?);
    zip.start_file(MANIFEST, deflated).map_err(file_error)?;
    let json = serde_json::to_vec_pretty(manifest).map_err(file_error)?;
    zip.write_all(&json).map_err(file_error)?;
    zip.start_file(DB_ENTRY, deflated).map_err(file_error)?;
    io::copy(&mut File::open(db).map_err(file_error)?, &mut zip).map_err(file_error)?;
    for (name, path) in assets {
        zip.start_file(format!("{ASSETS_PREFIX}{name}"), deflated)
            .map_err(file_error)?;
        io::copy(&mut File::open(path).map_err(file_error)?, &mut zip).map_err(file_error)?;
    }
    zip.finish()
        .map_err(file_error)?
        .sync_all()
        .map_err(file_error)
}

fn not_a_project() -> CommandError {
    CommandError::validation("file", Message::new("error.notAProject"))
}

fn newer_project() -> CommandError {
    CommandError::validation("file", Message::new("error.newerProject"))
}
