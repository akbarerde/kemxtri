//! SQLite storage: opening the database and running per-module migrations.
//!
//! Each module owns an ordered list of migration steps. Progress is tracked
//! per module in `schema_migrations`, so modules can add steps independently.

use std::path::Path;
use std::time::Duration;

use kemxtri_kernel::clock::Clock;
use rusqlite::{Connection, OptionalExtension};

/// The ordered schema steps owned by one module.
#[derive(Clone, Copy, Debug)]
pub struct ModuleMigrations {
    /// Module name, also the prefix of the module's tables.
    pub module: &'static str,
    /// `(version, sql)` pairs; versions start at 1 and rise by 1.
    pub steps: &'static [(u32, &'static str)],
}

/// A migration step recorded as applied.
#[derive(Debug, PartialEq)]
pub struct AppliedMigration {
    pub module: String,
    pub version: u32,
}

/// Storage failures.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("cannot create the data folder: {0}")]
    Io(#[from] std::io::Error),
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("migration {module} v{version} is out of order")]
    InvalidMigrationOrder { module: String, version: u32 },
    /// A module is past this app's last step, or unknown to it.
    #[error("This data was saved by a newer KEMXTRI Console. Install the latest version.")]
    NewerData,
}

/// The composition root's own tables.
pub const SYSTEM_MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "system",
    steps: &[(
        1,
        "CREATE TABLE system_settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) STRICT;",
    )],
};

/// Every module's migrations, in the order they are applied.
pub fn all_migrations() -> Vec<ModuleMigrations> {
    vec![
        SYSTEM_MIGRATIONS,
        ModuleMigrations {
            module: kemxtri_projects::MODULE,
            steps: kemxtri_projects::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_artwork::MODULE,
            steps: kemxtri_artwork::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_dataset::MODULE,
            steps: kemxtri_dataset::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_merge::MODULE,
            steps: kemxtri_merge::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_export::MODULE,
            steps: kemxtri_export::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_inventory::MODULE,
            steps: kemxtri_inventory::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_partners::MODULE,
            steps: kemxtri_partners::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_finance::MODULE,
            steps: kemxtri_finance::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_purchasing::MODULE,
            steps: kemxtri_purchasing::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_sales::MODULE,
            steps: kemxtri_sales::migrations(),
        },
        ModuleMigrations {
            module: kemxtri_organizer::MODULE,
            steps: kemxtri_organizer::migrations(),
        },
    ]
}

/// Opens (creating if needed) the database at `path`, with WAL journaling,
/// foreign keys on and a 5 s busy timeout.
pub fn open_database(path: &Path) -> Result<Connection, DbError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    conn.busy_timeout(Duration::from_millis(5000))?;
    Ok(conn)
}

/// Applies every pending step, each in its own transaction, and returns the
/// steps applied by this call. Data from a newer app is refused before any
/// step runs.
pub fn migrate(
    conn: &mut Connection,
    modules: &[ModuleMigrations],
    clock: &dyn Clock,
) -> Result<Vec<AppliedMigration>, DbError> {
    validate_order(modules)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            module TEXT NOT NULL,
            version INTEGER NOT NULL,
            applied_at_ms INTEGER NOT NULL,
            PRIMARY KEY (module, version)
        ) STRICT;",
    )?;
    ensure_not_newer(conn, modules)?;
    let mut applied = Vec::new();
    for module in modules {
        let current: u32 = conn
            .query_row(
                "SELECT MAX(version) FROM schema_migrations WHERE module = ?1",
                [module.module],
                |r| r.get::<_, Option<u32>>(0),
            )?
            .unwrap_or(0);
        for &(version, sql) in module.steps.iter().filter(|(v, _)| *v > current) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (module, version, applied_at_ms) VALUES (?1, ?2, ?3)",
                (module.module, version, clock.now_unix_ms()),
            )?;
            tx.commit()?;
            applied.push(AppliedMigration {
                module: module.module.to_owned(),
                version,
            });
        }
    }
    Ok(applied)
}

/// The highest applied version per module, ordered by module name.
pub fn applied_migrations(conn: &Connection) -> Result<Vec<AppliedMigration>, DbError> {
    let exists = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !exists {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare(
        "SELECT module, MAX(version) FROM schema_migrations GROUP BY module ORDER BY module",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(AppliedMigration {
            module: r.get(0)?,
            version: r.get(1)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Fails with [`DbError::NewerData`] when the database holds a module this
/// app doesn't know, or a version past the module's last step here.
pub fn ensure_not_newer(conn: &Connection, modules: &[ModuleMigrations]) -> Result<(), DbError> {
    for applied in applied_migrations(conn)? {
        let known = modules
            .iter()
            .find(|m| m.module == applied.module)
            .is_some_and(|m| applied.version as usize <= m.steps.len());
        if !known {
            return Err(DbError::NewerData);
        }
    }
    Ok(())
}

fn validate_order(modules: &[ModuleMigrations]) -> Result<(), DbError> {
    for module in modules {
        for (expected, &(version, _)) in (1u32..).zip(module.steps) {
            if version != expected {
                return Err(DbError::InvalidMigrationOrder {
                    module: module.module.to_owned(),
                    version,
                });
            }
        }
    }
    Ok(())
}
