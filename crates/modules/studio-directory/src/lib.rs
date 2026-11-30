//! The studio directory: the project and wristband facts the ERP needs
//! (material, quantity, printed rows, lock state, links to a customer or a
//! Sales Order). Studio owns the projects themselves; the server keeps only
//! these rows, so Inventory and Sales never open Studio's data.
//!
//! The module is storage and shapes only: it has no rules of its own.

use kemxtri_postgres::{Audit, ModuleMigrations, Tx};
use postgres::Row;
use serde::Serialize;

/// Module name.
pub const MODULE: &str = "studio";
/// PostgreSQL schema of the module's tables.
pub const SCHEMA: &str = "studio";

const STEPS: &[(u32, &str)] = &[(
    1,
    "CREATE TABLE studio.projects (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        customer_id TEXT,
        sales_order_id TEXT,
        status TEXT NOT NULL DEFAULT 'active',
        updated_at_ms BIGINT NOT NULL,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE TABLE studio.wristbands (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES studio.projects(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        material TEXT NOT NULL DEFAULT '',
        quantity BIGINT NOT NULL CHECK (quantity BETWEEN 1 AND 100000),
        printed_last_row BIGINT CHECK (printed_last_row >= 1),
        export_locked BOOLEAN NOT NULL DEFAULT FALSE,
        status TEXT NOT NULL CHECK (status IN ('in_progress', 'ready_to_export', 'exported')),
        issued_codes BIGINT NOT NULL DEFAULT 0 CHECK (issued_codes >= 0),
        updated_at_ms BIGINT NOT NULL,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX studio_wristbands_by_project ON studio.wristbands (project_id);

    -- What each Generate run printed: the dashboard's sheet and row totals.
    CREATE TABLE studio.export_runs (
        id TEXT PRIMARY KEY,
        wristband_id TEXT NOT NULL,
        project_id TEXT NOT NULL,
        scope TEXT NOT NULL CHECK (scope IN ('all', 'new_rows', 'reprint')),
        first_row BIGINT NOT NULL CHECK (first_row >= 1),
        last_row BIGINT NOT NULL CHECK (last_row >= first_row),
        first_sheet BIGINT NOT NULL CHECK (first_sheet >= 1),
        last_sheet BIGINT NOT NULL CHECK (last_sheet >= first_sheet),
        generated_at_ms BIGINT NOT NULL,
        changed_by TEXT NOT NULL,
        changed_at_ms BIGINT NOT NULL
    );
    CREATE INDEX studio_export_runs_by_time ON studio.export_runs (generated_at_ms);",
)];

pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        module: MODULE,
        schema: SCHEMA,
        steps: STEPS,
    }
}

/// A project as the directory knows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRow {
    pub id: String,
    pub name: String,
    pub customer_id: Option<String>,
    pub sales_order_id: Option<String>,
    pub status: String,
    pub updated_at_ms: i64,
}

/// A wristband as the directory knows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WristbandRow {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub material: String,
    pub quantity: u32,
    /// The last row of the printed output while the wristband stays locked
    /// after a Generate; `None` otherwise.
    pub printed_last_row: Option<u32>,
    pub export_locked: bool,
    pub status: String,
    /// Codes in use (active in the registry).
    pub issued_codes: u32,
    pub updated_at_ms: i64,
}

/// One Generate run: the sheets and rows it printed and when.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRunRow {
    pub id: String,
    pub wristband_id: String,
    pub project_id: String,
    pub scope: String,
    pub first_row: u32,
    pub last_row: u32,
    pub first_sheet: u32,
    pub last_sheet: u32,
    pub generated_at_ms: i64,
}

impl ExportRunRow {
    pub fn sheets(&self) -> u32 {
        self.last_sheet - self.first_sheet + 1
    }

    pub fn rows(&self) -> u32 {
        self.last_row - self.first_row + 1
    }
}

const PROJECT_COLUMNS: &str = "id, name, customer_id, sales_order_id, status, updated_at_ms";
const WRISTBAND_COLUMNS: &str = "id, project_id, name, material, quantity, printed_last_row,
    export_locked, status, issued_codes, updated_at_ms";

pub struct StudioDirectory<'a, 'b> {
    tx: &'a Tx<'b>,
    audit: &'a Audit,
}

impl<'a, 'b> StudioDirectory<'a, 'b> {
    pub fn new(tx: &'a Tx<'b>, audit: &'a Audit) -> Self {
        Self { tx, audit }
    }

    pub fn project(&self, id: &str) -> Result<Option<ProjectRow>, postgres::Error> {
        self.tx
            .query_opt(
                &format!("SELECT {PROJECT_COLUMNS} FROM studio.projects WHERE id = $1"),
                &[&id],
            )?
            .as_ref()
            .map(read_project)
            .transpose()
    }

    /// Every project, oldest name first, as bytes (like SQLite did).
    pub fn projects(&self) -> Result<Vec<ProjectRow>, postgres::Error> {
        self.tx
            .query(
                &format!(
                    "SELECT {PROJECT_COLUMNS} FROM studio.projects
                     ORDER BY name COLLATE \"C\", id COLLATE \"C\""
                ),
                &[],
            )?
            .iter()
            .map(read_project)
            .collect()
    }

    pub fn wristband(&self, id: &str) -> Result<Option<WristbandRow>, postgres::Error> {
        self.tx
            .query_opt(
                &format!("SELECT {WRISTBAND_COLUMNS} FROM studio.wristbands WHERE id = $1"),
                &[&id],
            )?
            .as_ref()
            .map(read_wristband)
            .transpose()
    }

    /// Every wristband, by project then name, as bytes (like SQLite did).
    pub fn wristbands(&self) -> Result<Vec<WristbandRow>, postgres::Error> {
        self.tx
            .query(
                &format!(
                    "SELECT {WRISTBAND_COLUMNS} FROM studio.wristbands
                     ORDER BY project_id COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\""
                ),
                &[],
            )?
            .iter()
            .map(read_wristband)
            .collect()
    }

    /// Projects that still hold a wristband that is not exported, wristbands
    /// in progress, and the codes in use across all wristbands.
    pub fn overview_counts(&self) -> Result<(u32, u32, u32), postgres::Error> {
        let row = self.tx.query_one(
            "SELECT
                (SELECT COUNT(*) FROM studio.projects p
                 WHERE EXISTS (SELECT 1 FROM studio.wristbands w
                               WHERE w.project_id = p.id AND w.status <> 'exported')),
                (SELECT COUNT(*) FROM studio.wristbands WHERE status = 'in_progress'),
                (SELECT COALESCE(SUM(issued_codes), 0)::BIGINT FROM studio.wristbands)",
            &[],
        )?;
        Ok((
            row.try_get::<_, i64>(0)? as u32,
            row.try_get::<_, i64>(1)? as u32,
            row.try_get::<_, i64>(2)? as u32,
        ))
    }

    /// Runs generated at or after `since_ms`, oldest first.
    pub fn export_runs_since(&self, since_ms: i64) -> Result<Vec<ExportRunRow>, postgres::Error> {
        self.tx
            .query(
                "SELECT id, wristband_id, project_id, scope, first_row, last_row, first_sheet,
                    last_sheet, generated_at_ms
                 FROM studio.export_runs WHERE generated_at_ms >= $1
                 ORDER BY generated_at_ms, id COLLATE \"C\"",
                &[&since_ms],
            )?
            .iter()
            .map(|row| {
                Ok(ExportRunRow {
                    id: row.try_get(0)?,
                    wristband_id: row.try_get(1)?,
                    project_id: row.try_get(2)?,
                    scope: row.try_get(3)?,
                    first_row: row.try_get::<_, i64>(4)? as u32,
                    last_row: row.try_get::<_, i64>(5)? as u32,
                    first_sheet: row.try_get::<_, i64>(6)? as u32,
                    last_sheet: row.try_get::<_, i64>(7)? as u32,
                    generated_at_ms: row.try_get(8)?,
                })
            })
            .collect()
    }

    pub fn upsert_export_run(&self, run: &ExportRunRow) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.export_runs (id, wristband_id, project_id, scope, first_row,
                 last_row, first_sheet, last_sheet, generated_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
             ON CONFLICT (id) DO UPDATE SET wristband_id = EXCLUDED.wristband_id,
                project_id = EXCLUDED.project_id, scope = EXCLUDED.scope,
                first_row = EXCLUDED.first_row, last_row = EXCLUDED.last_row,
                first_sheet = EXCLUDED.first_sheet, last_sheet = EXCLUDED.last_sheet,
                generated_at_ms = EXCLUDED.generated_at_ms, changed_by = EXCLUDED.changed_by,
                changed_at_ms = EXCLUDED.changed_at_ms",
            &[
                &run.id,
                &run.wristband_id,
                &run.project_id,
                &run.scope,
                &i64::from(run.first_row),
                &i64::from(run.last_row),
                &i64::from(run.first_sheet),
                &i64::from(run.last_sheet),
                &run.generated_at_ms,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_project(&self, project: &ProjectRow) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.projects
                (id, name, customer_id, sales_order_id, status, updated_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name,
                customer_id = EXCLUDED.customer_id, sales_order_id = EXCLUDED.sales_order_id,
                status = EXCLUDED.status, updated_at_ms = EXCLUDED.updated_at_ms,
                changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms",
            &[
                &project.id,
                &project.name,
                &project.customer_id,
                &project.sales_order_id,
                &project.status,
                &project.updated_at_ms,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_wristband(&self, wristband: &WristbandRow) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.wristbands
                (id, project_id, name, material, quantity, printed_last_row, export_locked,
                 status, issued_codes, updated_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             ON CONFLICT (id) DO UPDATE SET project_id = EXCLUDED.project_id,
                name = EXCLUDED.name, material = EXCLUDED.material, quantity = EXCLUDED.quantity,
                printed_last_row = EXCLUDED.printed_last_row,
                export_locked = EXCLUDED.export_locked, status = EXCLUDED.status,
                issued_codes = EXCLUDED.issued_codes, updated_at_ms = EXCLUDED.updated_at_ms,
                changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms",
            &[
                &wristband.id,
                &wristband.project_id,
                &wristband.name,
                &wristband.material,
                &i64::from(wristband.quantity),
                &wristband.printed_last_row.map(i64::from),
                &wristband.export_locked,
                &wristband.status,
                &i64::from(wristband.issued_codes),
                &wristband.updated_at_ms,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }
}

fn read_project(row: &Row) -> Result<ProjectRow, postgres::Error> {
    Ok(ProjectRow {
        id: row.try_get(0)?,
        name: row.try_get(1)?,
        customer_id: row.try_get(2)?,
        sales_order_id: row.try_get(3)?,
        status: row.try_get(4)?,
        updated_at_ms: row.try_get(5)?,
    })
}

fn read_wristband(row: &Row) -> Result<WristbandRow, postgres::Error> {
    Ok(WristbandRow {
        id: row.try_get(0)?,
        project_id: row.try_get(1)?,
        name: row.try_get(2)?,
        material: row.try_get(3)?,
        quantity: row.try_get::<_, i64>(4)? as u32,
        printed_last_row: row.try_get::<_, Option<i64>>(5)?.map(|row| row as u32),
        export_locked: row.try_get(6)?,
        status: row.try_get(7)?,
        issued_codes: row.try_get::<_, i64>(8)? as u32,
        updated_at_ms: row.try_get(9)?,
    })
}
