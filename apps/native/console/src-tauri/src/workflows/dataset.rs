//! Dataset use cases that need the wristband's settings (project,
//! category, quantity, add-ons) from the projects module, and imports that
//! also set the wristband's quantity, in one transaction.

use kemxtri_dataset::{
    AddOnsInput, CodeCheckDto, DatasetDto, Datasets, NumberFormatDto, QrFormatDto, QrSourceDto,
    RecordsPageDto,
};
use kemxtri_kernel::clock::SystemClock;
use kemxtri_projects::{Projects, WristbandDto, WristbandInput};
use rusqlite::Connection;

use crate::error::CommandError;
use crate::state::AppState;

pub fn add_ons(wristband: &WristbandDto) -> AddOnsInput {
    AddOnsInput {
        qr_code: wristband.qr_code,
        sequential_number: wristband.sequential_number,
    }
}

fn wristband(conn: &Connection, id: &str) -> Result<WristbandDto, CommandError> {
    Ok(Projects::new(conn, &SystemClock).get_wristband(id)?)
}

fn dataset_of(conn: &Connection, wristband: &WristbandDto) -> Result<DatasetDto, CommandError> {
    Ok(Datasets::new(conn, &SystemClock).dataset(&wristband.id, &wristband.category)?)
}

pub fn dataset(state: &AppState, id: &str) -> Result<DatasetDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    dataset_of(&conn, &wristband)
}

pub fn set_number_format(
    state: &AppState,
    id: &str,
    format: NumberFormatDto,
) -> Result<DatasetDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Datasets::new(&conn, &SystemClock).set_number_format(id, format, wristband.quantity)?;
    dataset_of(&conn, &wristband)
}

pub fn generate_qr(
    state: &AppState,
    id: &str,
    format: QrFormatDto,
) -> Result<DatasetDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Datasets::new(&conn, &SystemClock).generate_qr(
        id,
        &wristband.project_id,
        format,
        wristband.quantity,
    )?;
    dataset_of(&conn, &wristband)
}

/// A dry run of [`put_rows`].
pub fn check_rows(
    state: &AppState,
    id: &str,
    rows: Vec<(u32, String)>,
    append: bool,
) -> Result<CodeCheckDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).check_codes(id, &wristband.project_id, rows, append)?)
}

/// Stores imported or typed codes and sets the wristband's quantity to
/// the new record count, all or nothing.
pub fn put_rows(
    state: &AppState,
    id: &str,
    rows: Vec<(u32, String)>,
    source: QrSourceDto,
    append: bool,
) -> Result<DatasetDto, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let projects = Projects::new(&conn, &SystemClock);
    let datasets = Datasets::new(&conn, &SystemClock);
    let current = projects.get_wristband(id)?;
    let count = datasets.put_codes(id, &current.project_id, rows, source, append)?;
    if current.sequential_number {
        datasets.check_number_width(id, &current.category, count)?;
    }
    let updated = projects.update_wristband(
        id,
        WristbandInput {
            name: current.name,
            category: current.category,
            quantity: count,
            security_cut: current.security_cut,
            qr_code: current.qr_code,
            sequential_number: current.sequential_number,
        },
    )?;
    let dataset = dataset_of(&conn, &updated)?;
    tx.commit()?;
    Ok(dataset)
}

pub fn records(
    state: &AppState,
    id: &str,
    offset: u32,
    limit: u32,
) -> Result<RecordsPageDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).records(
        id,
        &wristband.category,
        add_ons(&wristband),
        wristband.quantity,
        offset,
        limit,
    )?)
}

pub fn codes_csv(state: &AppState, id: &str) -> Result<String, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Ok(Datasets::new(&conn, &SystemClock).codes_csv(
        id,
        &wristband.category,
        add_ons(&wristband),
        wristband.quantity,
    )?)
}

pub fn unlock(state: &AppState, id: &str) -> Result<DatasetDto, CommandError> {
    let conn = state.lock_db()?;
    let wristband = wristband(&conn, id)?;
    Datasets::new(&conn, &SystemClock).unlock(id)?;
    dataset_of(&conn, &wristband)
}
