//! The studio directory, filled from Studio's own SQLite tables.

use kemxtri_export::Exports;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_postgres::{Audit, Tx};
use kemxtri_studio_directory::{ExportRunRow, ProjectRow, StudioDirectory, WristbandRow};
use rusqlite::Connection;

use super::{ImportCount, ImportError};

pub(super) const TABLES: &[(&str, &str)] = &[
    ("studio.projects", "TRUE"),
    ("studio.wristbands", "TRUE"),
    ("studio.export_runs", "TRUE"),
];

pub(super) fn import_studio(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
) -> Result<ImportCount, ImportError> {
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

    let mut runs = 0;
    let mut statement = src.prepare(
        "SELECT id, wristband_id, project_id, scope, first_row, last_row, first_sheet,
            last_sheet, generated_at_ms FROM export_runs ORDER BY generated_at_ms, id",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        directory.upsert_export_run(&ExportRunRow {
            id: row.get(0)?,
            wristband_id: row.get(1)?,
            project_id: row.get(2)?,
            scope: row.get(3)?,
            first_row: row.get(4)?,
            last_row: row.get(5)?,
            first_sheet: row.get(6)?,
            last_sheet: row.get(7)?,
            generated_at_ms: row.get(8)?,
        })?;
        runs += 1;
    }
    Ok(ImportCount {
        module: "studio",
        tables: vec![
            ("projects", projects),
            ("wristbands", wristbands),
            ("export_runs", runs),
        ],
    })
}
