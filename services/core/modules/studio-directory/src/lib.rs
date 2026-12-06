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

const STEPS: &[(u32, &str)] = &[
    (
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
    ),
    (
        2,
        // The sheets each Generate run took (idempotent on the run key), so
        // an offline or retried call takes them once and can give them back.
        "CREATE TABLE studio.production_runs (
            run_key TEXT PRIMARY KEY,
            wristband_id TEXT NOT NULL,
            material TEXT NOT NULL,
            sheets BIGINT NOT NULL CHECK (sheets >= 0),
            reference TEXT NOT NULL,
            item_id TEXT,
            movement_id TEXT,
            value_sen BIGINT NOT NULL DEFAULT 0,
            state TEXT NOT NULL CHECK (state IN ('taken', 'returned')),
            changed_by TEXT NOT NULL,
            changed_at_ms BIGINT NOT NULL
        );",
    ),
    (
        3,
        // Hub stage 4: shared projects. Each check-in adds a bundle version
        // (the project's `.kemxtri` file in the file store); one PC at a
        // time holds a project's lock.
        "CREATE TABLE studio.bundles (
            project_id TEXT NOT NULL,
            version BIGINT NOT NULL CHECK (version >= 1),
            sha256 TEXT NOT NULL,
            size BIGINT NOT NULL CHECK (size >= 0),
            created_by TEXT NOT NULL,
            created_at_ms BIGINT NOT NULL,
            PRIMARY KEY (project_id, version)
        );
        CREATE INDEX studio_bundles_by_sha ON studio.bundles (sha256);
        CREATE TABLE studio.locks (
            project_id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            device_id TEXT NOT NULL,
            device_name TEXT NOT NULL DEFAULT '',
            since_ms BIGINT NOT NULL,
            base_version BIGINT NOT NULL DEFAULT 0
        );",
    ),
    (
        4,
        // Offline printing: a run reported by Studio after the fact
        // (a production event) can find the stock gone; it is then `held`
        // until an Owner has received stock and books it. A run returned
        // before it was ever taken leaves a tombstone, so a late take is refused.
        "ALTER TABLE studio.production_runs DROP CONSTRAINT production_runs_state_check;
        ALTER TABLE studio.production_runs ADD CONSTRAINT production_runs_state_check
            CHECK (state IN ('taken', 'returned', 'held'));
        ALTER TABLE studio.production_runs ADD COLUMN printed_at_ms BIGINT;
        ALTER TABLE studio.production_runs ADD COLUMN held_reason TEXT;",
    ),
    (
        5,
        // One code registry for every PC: a code (a QR or number printed on a
        // wristband) is registered once, globally, for the wristband it was
        // issued to. Retired codes stay, so they are never issued again.
        "CREATE TABLE studio.issued_codes (
            code TEXT PRIMARY KEY,
            wristband_id TEXT NOT NULL,
            project_id TEXT NOT NULL,
            source TEXT NOT NULL CHECK (source IN ('generated', 'imported', 'manual')),
            status TEXT NOT NULL CHECK (status IN ('active', 'retired')),
            issued_at_ms BIGINT NOT NULL,
            retired_at_ms BIGINT
        );
        CREATE INDEX studio_issued_codes_by_wristband ON studio.issued_codes (wristband_id, status);",
    ),
    (6, "ALTER TABLE studio.issued_codes ADD COLUMN changed_by TEXT NOT NULL DEFAULT 'legacy'"),
    (
        7,
        "ALTER TABLE studio.issued_codes
            ADD COLUMN audit_ref UUID NOT NULL DEFAULT gen_random_uuid() UNIQUE;",
    ),
    (
        8,
        "ALTER TABLE studio.wristbands ADD COLUMN retirement_scope UUID NOT NULL DEFAULT gen_random_uuid();
         CREATE FUNCTION studio.rotate_retirement_scope() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             NEW.retirement_scope := gen_random_uuid();
             RETURN NEW;
         END;
         $$;
         CREATE TRIGGER studio_retirement_scope BEFORE UPDATE OF project_id ON studio.wristbands
         FOR EACH ROW WHEN (OLD.project_id IS DISTINCT FROM NEW.project_id)
         EXECUTE FUNCTION studio.rotate_retirement_scope();
         CREATE TABLE studio.retirement_scope_tombstones (
             wristband_id TEXT PRIMARY KEY,
             scope UUID NOT NULL
         );
         CREATE FUNCTION studio.retire_wristband_scope() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             INSERT INTO studio.retirement_scope_tombstones (wristband_id, scope)
             VALUES (OLD.id, gen_random_uuid())
             ON CONFLICT (wristband_id) DO UPDATE SET scope = EXCLUDED.scope;
             RETURN OLD;
         END;
         $$;
         CREATE TRIGGER studio_retirement_scope_deleted AFTER DELETE ON studio.wristbands
         FOR EACH ROW EXECUTE FUNCTION studio.retire_wristband_scope();
         CREATE TABLE studio.project_scope_tombstones (
             project_id TEXT PRIMARY KEY,
             scope UUID NOT NULL
         );
         CREATE FUNCTION studio.retire_project_scope() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN
             INSERT INTO studio.project_scope_tombstones (project_id, scope)
             VALUES (OLD.id, gen_random_uuid())
             ON CONFLICT (project_id) DO UPDATE SET scope = EXCLUDED.scope;
             RETURN OLD;
         END;
         $$;
         CREATE TRIGGER studio_project_scope_deleted AFTER DELETE ON studio.projects
         FOR EACH ROW EXECUTE FUNCTION studio.retire_project_scope();",
    ),
];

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

    pub fn upsert_export_run(&self, run: &ExportRunRow) -> Result<bool, postgres::Error> {
        let changed = self.tx.execute(
            "INSERT INTO studio.export_runs (id, wristband_id, project_id, scope, first_row,
                 last_row, first_sheet, last_sheet, generated_at_ms, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
             ON CONFLICT (id) DO UPDATE SET project_id = EXCLUDED.project_id, scope = EXCLUDED.scope,
                first_row = EXCLUDED.first_row, last_row = EXCLUDED.last_row,
                first_sheet = EXCLUDED.first_sheet, last_sheet = EXCLUDED.last_sheet,
                generated_at_ms = EXCLUDED.generated_at_ms, changed_by = EXCLUDED.changed_by,
                changed_at_ms = EXCLUDED.changed_at_ms
             WHERE studio.export_runs.wristband_id = EXCLUDED.wristband_id",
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
        Ok(changed == 1)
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

/// One Generate run's sheets taken from stock (idempotent on `run_key`).
#[derive(Debug, Clone, PartialEq)]
pub struct ProductionRun {
    pub run_key: String,
    pub wristband_id: String,
    pub material: String,
    pub sheets: u32,
    pub reference: String,
    /// Absent when the material is not stocked in sheets: nothing was taken.
    pub item_id: Option<String>,
    pub movement_id: Option<String>,
    pub value_sen: i64,
    pub returned: bool,
    /// Reported after printing while the stock was short: nothing is taken or
    /// booked until an Owner books it.
    pub held: bool,
    /// When the run printed (a production event), if Studio said.
    pub printed_at_ms: Option<i64>,
    /// Why it is held (a message key).
    pub held_reason: Option<String>,
}

impl StudioDirectory<'_, '_> {
    /// Serializes the take, event, return and booking of one run until the
    /// transaction ends, so a return that races its take can't be missed.
    pub fn guard_run(&self, run_key: &str) -> Result<(), postgres::Error> {
        self.tx.execute(
            "SELECT pg_advisory_xact_lock(hashtext('studio.run:' || $1))",
            &[&run_key],
        )?;
        Ok(())
    }

    /// The run with `run_key`, locked for the rest of the transaction.
    pub fn production_run(&self, run_key: &str) -> Result<Option<ProductionRun>, postgres::Error> {
        self.tx
            .query_opt(
                "SELECT run_key, wristband_id, material, sheets, reference, item_id,
                        movement_id, value_sen, state, printed_at_ms, held_reason
                 FROM studio.production_runs WHERE run_key = $1 FOR UPDATE",
                &[&run_key],
            )?
            .map(|row| {
                Ok(ProductionRun {
                    run_key: row.try_get(0)?,
                    wristband_id: row.try_get(1)?,
                    material: row.try_get(2)?,
                    sheets: u32::try_from(row.try_get::<_, i64>(3)?).unwrap_or(0),
                    reference: row.try_get(4)?,
                    item_id: row.try_get(5)?,
                    movement_id: row.try_get(6)?,
                    value_sen: row.try_get(7)?,
                    returned: row.try_get::<_, String>(8)? == "returned",
                    held: row.try_get::<_, String>(8)? == "held",
                    printed_at_ms: row.try_get(9)?,
                    held_reason: row.try_get(10)?,
                })
            })
            .transpose()
    }

    pub fn insert_production_run(&self, run: &ProductionRun) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.production_runs (run_key, wristband_id, material, sheets, reference,
                 item_id, movement_id, value_sen, state, changed_by, changed_at_ms,
                 printed_at_ms, held_reason)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            &[
                &run.run_key,
                &run.wristband_id,
                &run.material,
                &i64::from(run.sheets),
                &run.reference,
                &run.item_id,
                &run.movement_id,
                &run.value_sen,
                &if run.held { "held" } else { "taken" },
                &self.audit.user_id,
                &self.audit.at_ms,
                &run.printed_at_ms,
                &run.held_reason,
            ],
        )?;
        Ok(())
    }

    /// A return that arrived before its take: the run is recorded as returned
    /// (taking nothing), so a take that arrives late is refused.
    pub fn insert_returned_tombstone(&self, run_key: &str) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.production_runs (run_key, wristband_id, material, sheets, reference,
                 item_id, movement_id, value_sen, state, changed_by, changed_at_ms)
             VALUES ($1, '', '', 0, '', NULL, NULL, 0, 'returned', $2, $3)
             ON CONFLICT (run_key) DO NOTHING",
            &[&run_key, &self.audit.user_id, &self.audit.at_ms],
        )?;
        Ok(())
    }

    /// Runs reported after printing that found the stock short, oldest first.
    pub fn held_runs(&self) -> Result<Vec<ProductionRun>, postgres::Error> {
        let keys: Vec<String> = self
            .tx
            .query(
                "SELECT run_key FROM studio.production_runs WHERE state = 'held'
                 ORDER BY COALESCE(printed_at_ms, changed_at_ms), run_key",
                &[],
            )?
            .iter()
            .map(|row| row.try_get(0))
            .collect::<Result<_, _>>()?;
        let mut runs = Vec::new();
        for key in keys {
            if let Some(run) = self.production_run(&key)? {
                runs.push(run);
            }
        }
        Ok(runs)
    }

    /// A held run was booked: its sheets are taken now.
    pub fn mark_production_booked(&self, run: &ProductionRun) -> Result<(), postgres::Error> {
        self.tx.execute(
            "UPDATE studio.production_runs SET state = 'taken', item_id = $2, movement_id = $3,
                value_sen = $4, reference = $5, held_reason = NULL, changed_by = $6, changed_at_ms = $7
             WHERE run_key = $1",
            &[
                &run.run_key,
                &run.item_id,
                &run.movement_id,
                &run.value_sen,
                &run.reference,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub fn mark_production_returned(&self, run_key: &str) -> Result<(), postgres::Error> {
        self.tx.execute(
            "UPDATE studio.production_runs SET state = 'returned', changed_by = $2, changed_at_ms = $3
             WHERE run_key = $1",
            &[&run_key, &self.audit.user_id, &self.audit.at_ms],
        )?;
        Ok(())
    }

    /// Forgets a wristband (and what it printed). Its reservation is the caller's to release.
    pub fn delete_wristband(&self, id: &str) -> Result<(), postgres::Error> {
        self.tx.execute(
            "DELETE FROM studio.export_runs WHERE wristband_id = $1",
            &[&id],
        )?;
        self.tx
            .execute("DELETE FROM studio.wristbands WHERE id = $1", &[&id])?;
        Ok(())
    }

    /// Forgets a project, its wristbands and their runs.
    pub fn delete_project(&self, id: &str) -> Result<(), postgres::Error> {
        self.tx.execute(
            "DELETE FROM studio.export_runs WHERE project_id = $1",
            &[&id],
        )?;
        self.tx
            .execute("DELETE FROM studio.locks WHERE project_id = $1", &[&id])?;
        self.tx
            .execute("DELETE FROM studio.bundles WHERE project_id = $1", &[&id])?;
        self.tx
            .execute("DELETE FROM studio.projects WHERE id = $1", &[&id])?;
        Ok(())
    }
}

/// The PC that holds a project (checked out) and the version it started from.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockRow {
    pub project_id: String,
    pub user_id: String,
    pub device_id: String,
    pub device_name: String,
    pub since_ms: i64,
    pub base_version: i64,
}

/// One checked-in version of a project's bundle.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleRow {
    pub project_id: String,
    pub version: i64,
    pub sha256: String,
    pub size: i64,
    pub created_by: String,
    pub created_at_ms: i64,
}

/// One registered code.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeRow {
    pub code: String,
    pub wristband_id: String,
    pub project_id: String,
    pub source: String,
    pub status: String,
    pub issued_at_ms: i64,
    pub retired_at_ms: Option<i64>,
}

/// Bundle versions kept per project.
pub const BUNDLES_KEPT: i64 = 10;

const LOCK_COLUMNS: &str = "project_id, user_id, device_id, device_name, since_ms, base_version";
const BUNDLE_COLUMNS: &str = "project_id, version, sha256, size, created_by, created_at_ms";

fn read_lock(row: &Row) -> Result<LockRow, postgres::Error> {
    Ok(LockRow {
        project_id: row.try_get(0)?,
        user_id: row.try_get(1)?,
        device_id: row.try_get(2)?,
        device_name: row.try_get(3)?,
        since_ms: row.try_get(4)?,
        base_version: row.try_get(5)?,
    })
}

fn read_bundle(row: &Row) -> Result<BundleRow, postgres::Error> {
    Ok(BundleRow {
        project_id: row.try_get(0)?,
        version: row.try_get(1)?,
        sha256: row.try_get(2)?,
        size: row.try_get(3)?,
        created_by: row.try_get(4)?,
        created_at_ms: row.try_get(5)?,
    })
}

impl StudioDirectory<'_, '_> {
    /// Serializes check-ins, check-outs and breaks of one project until the
    /// transaction ends (the lock row may not exist yet).
    pub fn guard_project(&self, project_id: &str) -> Result<(), postgres::Error> {
        self.tx.execute(
            "SELECT pg_advisory_xact_lock(hashtext('studio.project:' || $1))",
            &[&project_id],
        )?;
        Ok(())
    }

    pub fn lock(&self, project_id: &str) -> Result<Option<LockRow>, postgres::Error> {
        self.tx
            .query_opt(
                &format!("SELECT {LOCK_COLUMNS} FROM studio.locks WHERE project_id = $1"),
                &[&project_id],
            )?
            .as_ref()
            .map(read_lock)
            .transpose()
    }

    pub fn locks(&self) -> Result<Vec<LockRow>, postgres::Error> {
        self.tx
            .query(&format!("SELECT {LOCK_COLUMNS} FROM studio.locks"), &[])?
            .iter()
            .map(read_lock)
            .collect()
    }

    pub fn put_lock(&self, lock: &LockRow) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.locks (project_id, user_id, device_id, device_name, since_ms, base_version)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (project_id) DO UPDATE SET user_id = EXCLUDED.user_id,
                device_id = EXCLUDED.device_id, device_name = EXCLUDED.device_name,
                since_ms = EXCLUDED.since_ms, base_version = EXCLUDED.base_version",
            &[
                &lock.project_id,
                &lock.user_id,
                &lock.device_id,
                &lock.device_name,
                &lock.since_ms,
                &lock.base_version,
            ],
        )?;
        Ok(())
    }

    /// Releases the project; whether a lock was there.
    pub fn delete_lock(&self, project_id: &str) -> Result<bool, postgres::Error> {
        Ok(self.tx.execute(
            "DELETE FROM studio.locks WHERE project_id = $1",
            &[&project_id],
        )? > 0)
    }

    /// The newest version of the project's bundle.
    pub fn latest_bundle(&self, project_id: &str) -> Result<Option<BundleRow>, postgres::Error> {
        self.tx
            .query_opt(
                &format!(
                    "SELECT {BUNDLE_COLUMNS} FROM studio.bundles WHERE project_id = $1
                     ORDER BY version DESC LIMIT 1"
                ),
                &[&project_id],
            )?
            .as_ref()
            .map(read_bundle)
            .transpose()
    }

    pub fn bundle(
        &self,
        project_id: &str,
        version: i64,
    ) -> Result<Option<BundleRow>, postgres::Error> {
        self.tx
            .query_opt(
                &format!(
                    "SELECT {BUNDLE_COLUMNS} FROM studio.bundles
                     WHERE project_id = $1 AND version = $2"
                ),
                &[&project_id, &version],
            )?
            .as_ref()
            .map(read_bundle)
            .transpose()
    }

    /// The newest bundle of every project that has one.
    pub fn latest_bundles(&self) -> Result<Vec<BundleRow>, postgres::Error> {
        self.tx
            .query(
                &format!(
                    "SELECT DISTINCT ON (project_id) {BUNDLE_COLUMNS} FROM studio.bundles
                     ORDER BY project_id, version DESC"
                ),
                &[],
            )?
            .iter()
            .map(read_bundle)
            .collect()
    }

    pub fn insert_bundle(&self, bundle: &BundleRow) -> Result<(), postgres::Error> {
        self.tx.execute(
            "INSERT INTO studio.bundles (project_id, version, sha256, size, created_by, created_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6)",
            &[
                &bundle.project_id,
                &bundle.version,
                &bundle.sha256,
                &bundle.size,
                &bundle.created_by,
                &bundle.created_at_ms,
            ],
        )?;
        Ok(())
    }

    /// Forgets all but the newest [`BUNDLES_KEPT`] versions of the project;
    /// returns the files (by hash) no version refers to any more.
    pub fn prune_bundles(&self, project_id: &str) -> Result<Vec<String>, postgres::Error> {
        let dropped: Vec<String> = self
            .tx
            .query(
                "DELETE FROM studio.bundles
                 WHERE project_id = $1 AND version <= (
                    SELECT COALESCE(MAX(version), 0) FROM studio.bundles WHERE project_id = $1
                 ) - $2
                 RETURNING sha256",
                &[&project_id, &BUNDLES_KEPT],
            )?
            .iter()
            .map(|row| row.try_get(0))
            .collect::<Result<_, _>>()?;
        let mut orphans = Vec::new();
        for sha in dropped {
            let used = self.tx.query_opt(
                "SELECT 1 FROM studio.bundles WHERE sha256 = $1 LIMIT 1",
                &[&sha],
            )?;
            if used.is_none() && !orphans.contains(&sha) {
                orphans.push(sha);
            }
        }
        Ok(orphans)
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

impl StudioDirectory<'_, '_> {
    /// Registers `codes` for the wristband, the free ones only, in one
    /// statement (a code already registered to another wristband is left as
    /// it is). Returns the codes now registered to this wristband and the
    /// ones that belong to another: the caller draws replacements for those.
    ///
    /// A code this wristband has retired may be registered again unless it was
    /// generated (generated codes are never issued twice).
    pub fn register_codes(
        &self,
        wristband_id: &str,
        project_id: &str,
        source: &str,
        codes: &[String],
        now_ms: i64,
    ) -> Result<Vec<String>, postgres::Error> {
        // Sorted: two PCs registering overlapping sets lock the rows in the
        // same order, so they wait for each other instead of deadlocking.
        let mut sorted: Vec<&String> = codes.iter().collect();
        sorted.sort();
        sorted.dedup();
        let sorted: Vec<String> = sorted.into_iter().cloned().collect();
        self.tx.execute(
            "INSERT INTO studio.issued_codes
                (code, wristband_id, project_id, source, status, issued_at_ms, changed_by)
             SELECT code, $2, $3, $4, 'active', $5, $6 FROM unnest($1::text[]) AS code ORDER BY code
             ON CONFLICT (code) DO UPDATE SET status = 'active', retired_at_ms = NULL,
                issued_at_ms = CASE WHEN studio.issued_codes.status = 'active'
                                   THEN studio.issued_codes.issued_at_ms ELSE EXCLUDED.issued_at_ms END,
                source = CASE WHEN studio.issued_codes.status = 'active'
                              THEN studio.issued_codes.source ELSE EXCLUDED.source END,
                project_id = EXCLUDED.project_id, changed_by = EXCLUDED.changed_by
             WHERE studio.issued_codes.wristband_id = EXCLUDED.wristband_id
               AND ((studio.issued_codes.status = 'retired' AND studio.issued_codes.source <> 'generated'
                     AND EXCLUDED.source <> 'generated')
                    OR studio.issued_codes.status = 'active')",
            &[
                &sorted,
                &wristband_id,
                &project_id,
                &source,
                &now_ms,
                &self.audit.user_id,
            ],
        )?;
        // Success means the registry confirms this wristband and project.
        let mine: Vec<String> = self
            .tx
            .query(
                "SELECT code FROM studio.issued_codes
                 WHERE code = ANY($1::text[]) AND wristband_id = $2 AND status = 'active'
                   AND project_id = $3",
                &[&sorted, &wristband_id, &project_id],
            )?
            .iter()
            .map(|row| row.try_get(0))
            .collect::<Result<_, _>>()?;
        let mine: std::collections::HashSet<&String> = mine.iter().collect();
        Ok(sorted
            .iter()
            .filter(|code| !mine.contains(code))
            .cloned()
            .collect())
    }

    /// Retires the wristband's `codes` (all of its active codes when `None`).
    pub fn retire_codes(
        &self,
        wristband_id: &str,
        codes: Option<&[String]>,
        now_ms: i64,
    ) -> Result<u64, postgres::Error> {
        match codes {
            Some(codes) => self.tx.execute(
                "UPDATE studio.issued_codes SET status = 'retired', retired_at_ms = $3, changed_by = $4
                 WHERE wristband_id = $1 AND status = 'active' AND code = ANY($2::text[])",
                &[&wristband_id, &codes.to_vec(), &now_ms, &self.audit.user_id],
            ),
            None => self.tx.execute(
                "UPDATE studio.issued_codes SET status = 'retired', retired_at_ms = $2, changed_by = $3
                 WHERE wristband_id = $1 AND status = 'active'",
                &[&wristband_id, &now_ms, &self.audit.user_id],
            ),
        }
    }

    /// Codes containing `needle`: an exact match first, then active before
    /// retired, then by code. At most `limit`.
    pub fn search_codes(&self, needle: &str, limit: i64) -> Result<Vec<CodeRow>, postgres::Error> {
        self.tx
            .query(
                "SELECT code, wristband_id, project_id, source, status, issued_at_ms, retired_at_ms
                 FROM studio.issued_codes WHERE position($1 in upper(code)) > 0
                 ORDER BY code = $1 DESC, status = 'active' DESC, code, issued_at_ms DESC
                 LIMIT $2",
                &[&needle, &limit],
            )?
            .iter()
            .map(|row| {
                Ok(CodeRow {
                    code: row.try_get(0)?,
                    wristband_id: row.try_get(1)?,
                    project_id: row.try_get(2)?,
                    source: row.try_get(3)?,
                    status: row.try_get(4)?,
                    issued_at_ms: row.try_get(5)?,
                    retired_at_ms: row.try_get(6)?,
                })
            })
            .collect()
    }

    /// Active and retired codes.
    pub fn code_counts(&self) -> Result<(i64, i64), postgres::Error> {
        let row = self.tx.query_one(
            "SELECT COUNT(*) FILTER (WHERE status = 'active'),
                    COUNT(*) FILTER (WHERE status = 'retired')
             FROM studio.issued_codes",
            &[],
        )?;
        Ok((row.try_get(0)?, row.try_get(1)?))
    }
}
