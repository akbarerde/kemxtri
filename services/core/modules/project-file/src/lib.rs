//! Project files: one project, with everything needed to reprint it, in a
//! `.kemxtri` zip and back.
//!
//! A file holds `project.json` (app, version, time, schema, project),
//! `project.db` (a database with the current schema and only this
//! project's rows) and `assets/<sha256>.<ext>`. Rows move table by table
//! with `ATTACH`; each module lists its tables in `portable_tables()`, so
//! nothing here knows a module's columns.
//!
//! Studio reads and writes these files, and the server's import builds the
//! first bundle of every project with the same code ([`snapshot`] and
//! [`Snapshot::write`]).

pub mod db;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use kemxtri_artwork::{ArtworkKindDto, Artworks, ArtworksError};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_kernel::portable::{OnImport, PortableTable};
use kemxtri_projects::{Projects, ProjectsError};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::db::{DbError, RETIRED_MODULES, all_migrations, applied_migrations, migrate};

/// The `app` a project file names. Kept from the one-PC app so files made
/// before the split still open.
pub const APP_NAME: &str = "KEMXTRI Console";
pub const MANIFEST: &str = "project.json";
pub const DB_ENTRY: &str = "project.db";
pub const ASSETS_PREFIX: &str = "assets/";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub app: String,
    pub version: String,
    pub created_at_ms: i64,
    pub schema: BTreeMap<String, u32>,
    pub project: ManifestProject,
    pub wristbands: u32,
}

#[derive(Serialize, Deserialize)]
pub struct ManifestProject {
    pub id: String,
    pub name: String,
}

/// What can go wrong while building a project file.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Projects(#[from] ProjectsError),
    #[error(transparent)]
    Artwork(#[from] ArtworksError),
    /// Reading or writing a file failed.
    #[error("{0}")]
    File(String),
}

fn file_error(error: impl std::fmt::Display) -> ExportError {
    ExportError::File(error.to_string())
}

/// Every module's per-project tables, in insert order.
pub fn tables() -> Vec<PortableTable> {
    [
        kemxtri_projects::portable_tables(),
        kemxtri_artwork::portable_tables(),
        kemxtri_dataset::portable_tables(),
        kemxtri_merge::portable_tables(),
        kemxtri_export::portable_tables(),
    ]
    .concat()
}

/// A project's rows copied into a fresh database, ready to be zipped. The
/// copy happens while the caller holds its connection; writing the file
/// ([`Snapshot::write`]) needs no connection.
pub struct Snapshot {
    pub manifest: Manifest,
    file_db: PathBuf,
    assets: Vec<String>,
}

/// Copies project `project_id`'s rows from `conn` into a new database in the
/// folder `scratch` (which must exist; the caller removes it afterwards).
/// `version` is the app version the manifest records.
pub fn snapshot(
    conn: &Connection,
    assets_dir: &Path,
    project_id: &str,
    scratch: &Path,
    version: &str,
) -> Result<Snapshot, ExportError> {
    let file_db = scratch.join(DB_ENTRY);
    {
        let mut file_conn = Connection::open(&file_db).map_err(DbError::from)?;
        migrate(&mut file_conn, &all_migrations(), &SystemClock)?;
    }
    let projects = Projects::new(conn, &SystemClock);
    let project = projects.get_project(project_id)?;
    let wristbands: Vec<String> = projects
        .list_wristbands(Some(project_id))?
        .into_iter()
        .map(|w| w.id)
        .collect();
    let assets = asset_names(conn, assets_dir, &wristbands)?;
    // Only this app's modules: a database that still carries the retired
    // ones (a full copy of the one-PC app) must not make a file that names
    // them, because opening it would call that "newer data".
    let schema = applied_migrations(conn)?
        .into_iter()
        .filter(|m| !RETIRED_MODULES.contains(&m.module.as_str()))
        .map(|m| (m.module, m.version))
        .collect();

    attach(conn, &file_db, "file")?;
    let copied = (|| -> Result<(), DbError> {
        for table in tables() {
            let keys = match table.owner {
                kemxtri_kernel::portable::Owner::Project => std::slice::from_ref(&project.id),
                kemxtri_kernel::portable::Owner::Wristband => wristbands.as_slice(),
            };
            copy_rows(conn, "main", "file", &table, keys)?;
        }
        Ok(())
    })();
    let _ = detach(conn, "file");
    copied?;

    let manifest = Manifest {
        app: APP_NAME.into(),
        version: version.into(),
        created_at_ms: SystemClock.now_unix_ms(),
        schema,
        project: ManifestProject {
            id: project.id.clone(),
            name: project.name.clone(),
        },
        wristbands: wristbands.len() as u32,
    };
    Ok(Snapshot {
        manifest,
        file_db,
        assets,
    })
}

impl Snapshot {
    /// The database the snapshot copied the project's rows into.
    pub fn database(&self) -> &Path {
        &self.file_db
    }

    /// The artwork file names the project refers to.
    pub fn assets(&self) -> &[String] {
        &self.assets
    }

    /// Writes the zip to `target` (through a `.partial` file). Returns the
    /// artwork files that were not in `assets_dir`: they are left out.
    pub fn write(&self, assets_dir: &Path, target: &Path) -> Result<Vec<String>, ExportError> {
        let mut files = Vec::new();
        let mut missing = Vec::new();
        for name in &self.assets {
            let path = assets_dir.join(name);
            if path.is_file() {
                files.push((name.clone(), path));
            } else {
                missing.push(name.clone());
            }
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(file_error)?;
        }
        // Unpredictable staging name next to the target, created
        // exclusively by zip_project: a planted link at a predictable
        // `.partial` path can no longer redirect the write.
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut partial_name = target.file_name().unwrap_or_default().to_os_string();
        partial_name.push(format!(".{}-{}.partial", std::process::id(), nanos));
        let partial = target.with_file_name(partial_name);
        let written = zip_project(&partial, &self.manifest, &self.file_db, &files)
            .and_then(|()| fs::rename(&partial, target).map_err(file_error));
        if written.is_err() {
            let _ = fs::remove_file(&partial);
        }
        written?;
        Ok(missing)
    }
}

/// Asset file names of the wristbands' artwork.
fn asset_names(
    conn: &Connection,
    assets_dir: &Path,
    wristbands: &[String],
) -> Result<Vec<String>, ExportError> {
    let artworks = Artworks::new(conn, &SystemClock, assets_dir);
    let mut names = Vec::new();
    for id in wristbands {
        if let Some(artwork) = artworks.get(id)? {
            if artwork.sha256.len() != 64
                || !artwork
                    .sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(ExportError::File(
                    "Invalid artwork SHA-256 in the project.".into(),
                ));
            }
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

pub fn attach(conn: &Connection, path: &Path, alias: &str) -> Result<(), DbError> {
    conn.execute(
        &format!("ATTACH DATABASE ?1 AS {alias}"),
        [path.to_string_lossy()],
    )?;
    Ok(())
}

pub fn detach(conn: &Connection, alias: &str) -> Result<(), DbError> {
    conn.execute(&format!("DETACH DATABASE {alias}"), [])?;
    Ok(())
}

/// The table's columns in `schema`, without a rowid alias (a lone INTEGER
/// primary key), which the destination numbers itself.
pub fn columns(conn: &Connection, schema: &str, table: &str) -> Result<Vec<String>, DbError> {
    let mut stmt = conn.prepare(&format!("PRAGMA {schema}.table_info(\"{table}\")"))?;
    let rows: Vec<(String, String, i64)> = stmt
        .query_map([], |r| Ok((r.get(1)?, r.get(2)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let key_count = rows.iter().filter(|(_, _, pk)| *pk > 0).count();
    Ok(rows
        .into_iter()
        .filter(|(_, kind, pk)| {
            !(key_count == 1 && *pk == 1 && kind.eq_ignore_ascii_case("INTEGER"))
        })
        .map(|(name, _, _)| name)
        .collect())
}

pub fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/// Copies `table`'s rows whose key is in `keys` from `from` to `to`; a
/// merged table overwrites rows with the same primary key.
pub fn copy_rows(
    conn: &Connection,
    from: &str,
    to: &str,
    table: &PortableTable,
    keys: &[String],
) -> Result<(), DbError> {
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
    conn.execute(&sql, rusqlite::params_from_iter(keys))?;
    Ok(())
}

/// Deletes `table`'s rows in the live database whose key is in `keys`.
pub fn delete_rows(
    conn: &Connection,
    table: &PortableTable,
    keys: &[String],
) -> Result<(), DbError> {
    if keys.is_empty() {
        return Ok(());
    }
    let sql = format!(
        "DELETE FROM main.\"{t}\" WHERE \"{k}\" IN ({p})",
        t = table.table,
        k = table.key,
        p = placeholders(keys.len()),
    );
    conn.execute(&sql, rusqlite::params_from_iter(keys))?;
    Ok(())
}

fn zip_project(
    to: &Path,
    manifest: &Manifest,
    db: &Path,
    assets: &[(String, PathBuf)],
) -> Result<(), ExportError> {
    let deflated = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);
    let mut zip = ZipWriter::new(File::create_new(to).map_err(file_error)?);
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
