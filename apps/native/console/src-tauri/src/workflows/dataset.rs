//! Data use cases that need the wristband (its project and quantity) from
//! the projects module, and imports that also set the wristband's
//! quantity, in one transaction.

use std::path::Path;

use kemxtri_dataset::{ColumnInput, DataDto, Datasets, RowsPageDto, table_data};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};
use rusqlite::Connection;

use crate::error::CommandError;
use crate::state::AppState;

fn wristband(conn: &Connection, id: &str) -> Result<WristbandDto, CommandError> {
    Ok(Projects::new(conn, &SystemClock).get_wristband(id)?)
}

pub fn data(state: &AppState, id: &str) -> Result<DataDto, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).data(id)?)
}

/// Checks columns for Create Data against the wristband's quantity.
pub fn check_columns(
    state: &AppState,
    id: &str,
    columns: &[ColumnInput],
) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).check_columns(columns, wristband.quantity)?)
}

/// Replaces the data with as many rows of new columns as the quantity.
pub fn create(
    state: &AppState,
    id: &str,
    columns: &[ColumnInput],
) -> Result<DataDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    let datasets = Datasets::new(&conn, &SystemClock);
    datasets.create(id, &wristband.project_id, columns, wristband.quantity)?;
    Ok(datasets.data(id)?)
}

/// Replaces the data with the file at `path` and sets the wristband's
/// quantity to its row count, all or nothing. The file is read before the
/// database is locked.
pub fn import_file(
    state: &AppState,
    id: &str,
    path: &str,
    has_header: bool,
) -> Result<DataDto, CommandError> {
    let path = Path::new(path);
    let (header, rows) = table_data(path, has_header)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
    let current = projects.get_wristband(id)?;
    let count = rows.len() as u32;
    datasets.import(id, &current.project_id, &file_name, &header, rows)?;
    if count != current.quantity {
        projects.update_wristband(
            id,
            WristbandInput {
                name: current.name,
                description: current.description,
                category: current.category,
                material: current.material,
                quantity: count,
                security_cut: current.security_cut,
            },
        )?;
    }
    let data = datasets.data(id)?;
    tx.commit()?;
    Ok(data)
}

pub fn rows(
    state: &AppState,
    id: &str,
    offset: u32,
    limit: u32,
) -> Result<RowsPageDto, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).rows(id, offset, limit)?)
}

pub fn csv(state: &AppState, id: &str) -> Result<String, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).csv(id)?)
}

pub fn unlock(state: &AppState, id: &str) -> Result<DataDto, CommandError> {
    let conn = state.lock_db()?;
    wristband(&conn, id)?;
    let datasets = Datasets::new(&conn, &SystemClock);
    datasets.unlock(id)?;
    Ok(datasets.data(id)?)
}
