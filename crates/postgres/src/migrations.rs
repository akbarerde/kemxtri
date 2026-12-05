use std::collections::{HashMap, HashSet};

use kemxtri_kernel::clock::{Clock, SystemClock};
use postgres::NoTls;

use crate::{DbError, Pool, quote_identifier};

#[derive(Clone, Copy, Debug)]
pub struct ModuleMigrations {
    pub module: &'static str,
    pub schema: &'static str,
    /// Versions start at 1 and increase by 1.
    pub steps: &'static [(u32, &'static str)],
}

#[derive(Debug, PartialEq, Eq)]
pub struct AppliedMigration {
    pub module: String,
    pub version: u32,
}

pub const SYSTEM_MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "system",
    schema: "system",
    steps: &[
        (
            1,
            "CREATE TABLE system.settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE system.idempotency (
            key TEXT NOT NULL,
            user_id TEXT NOT NULL,
            command TEXT NOT NULL,
            status INT NOT NULL,
            body JSONB NOT NULL,
            created_at_ms BIGINT NOT NULL,
            PRIMARY KEY (user_id, key)
        );",
        ),
        (
            2,
            "ALTER TABLE system.idempotency ADD COLUMN request_fingerprint BYTEA;",
        ),
    ],
};

pub fn migrate(
    pool: &Pool,
    modules: &[ModuleMigrations],
) -> Result<Vec<AppliedMigration>, DbError> {
    validate_order(modules)?;

    // A dedicated connection holds the lock while the worker commits each module.
    let mut lock_connection = pool.config.connect(NoTls)?;
    let mut lock = lock_connection.transaction()?;
    lock.batch_execute("SELECT pg_advisory_xact_lock(4207)")?;

    let mut connection = pool.connections.get()?;
    connection.batch_execute(
        "CREATE TABLE IF NOT EXISTS public.schema_migrations (
            module TEXT NOT NULL,
            version INT NOT NULL,
            applied_at_ms BIGINT NOT NULL,
            PRIMARY KEY (module, version)
        )",
    )?;
    let versions = applied_versions(&mut connection, modules)?;

    let mut applied = Vec::new();
    for module in modules {
        let current = versions.get(module.module).copied().unwrap_or_default();
        let steps = &module.steps[current..];
        if steps.is_empty() {
            continue;
        }
        let mut tx = connection.transaction()?;
        let schema = quote_identifier(module.schema);
        tx.batch_execute(&format!("CREATE SCHEMA IF NOT EXISTS {schema}"))?;
        for &(version, sql) in steps {
            tx.batch_execute(sql)?;
            tx.execute(
                "INSERT INTO public.schema_migrations (module, version, applied_at_ms)
                 VALUES ($1, $2, $3)",
                &[
                    &module.module,
                    &(version as i32),
                    &SystemClock.now_unix_ms(),
                ],
            )?;
            applied.push(AppliedMigration {
                module: module.module.to_owned(),
                version,
            });
        }
        tx.commit()?;
    }
    lock.commit()?;
    Ok(applied)
}

/// Reject both older and newer schemas without changing the database.
pub fn require_current(pool: &Pool, modules: &[ModuleMigrations]) -> Result<(), DbError> {
    validate_order(modules)?;
    let mut connection = pool.connections.get()?;
    let versions = applied_versions(&mut connection, modules)?;
    for module in modules {
        let current = versions.get(module.module).copied().unwrap_or_default();
        if current < module.steps.len() {
            return Err(DbError::PendingMigration {
                module: module.module.to_owned(),
                version: current + 1,
            });
        }
    }
    Ok(())
}

fn applied_versions(
    connection: &mut postgres::Client,
    modules: &[ModuleMigrations],
) -> Result<HashMap<String, usize>, DbError> {
    let mut versions = HashMap::new();
    for row in connection.query(
        "SELECT module, MAX(version), COUNT(*), MIN(version)
         FROM public.schema_migrations GROUP BY module ORDER BY module",
        &[],
    )? {
        let module: String = row.try_get(0)?;
        let version: i32 = row.try_get(1)?;
        let count: i64 = row.try_get(2)?;
        let first: i32 = row.try_get(3)?;
        let Some(known) = modules.iter().find(|known| known.module == module) else {
            return Err(DbError::NewerData { module, version });
        };
        if version as i64 > known.steps.len() as i64 {
            return Err(DbError::NewerData { module, version });
        }
        if first != 1 || count != i64::from(version) {
            return Err(DbError::InvalidMigrationOrder {
                module,
                version: i64::from(version),
            });
        }
        versions.insert(module, version as usize);
    }

    Ok(versions)
}

fn validate_order(modules: &[ModuleMigrations]) -> Result<(), DbError> {
    let mut names = HashSet::new();
    for module in modules {
        if !names.insert(module.module) {
            return Err(DbError::InvalidMigrationOrder {
                module: module.module.into(),
                version: 0,
            });
        }
        for (expected, &(version, _)) in (1..).zip(module.steps) {
            if version != expected || version > i32::MAX as u32 {
                return Err(DbError::InvalidMigrationOrder {
                    module: module.module.into(),
                    version: i64::from(version),
                });
            }
        }
    }
    Ok(())
}
