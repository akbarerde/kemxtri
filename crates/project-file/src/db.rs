//! SQLite storage: opening the database and running per-module migrations.
//!
//! Each module owns an ordered list of migration steps. Progress is tracked
//! per module in `schema_migrations`, so modules can add steps independently.

use std::collections::BTreeSet;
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
    #[error("This data was saved by a newer KEMXTRI Studio. Install the latest version.")]
    NewerData,
    /// The stored schema objects do not match the compiled migrations: the
    /// database claims versions whose DDL it does not actually have.
    #[error("database schema does not match this version of KEMXTRI Studio")]
    SchemaMismatch,
}

/// Modules of the one-PC app that now live on the server. Their tables stay
/// in this database untouched, and their recorded versions are not
/// "newer data": a copy of today's full database opens in Studio as it is.
/// (The organizer module is still recorded under its old name, `portal`.)
pub const RETIRED_MODULES: &[&str] = &[
    "inventory",
    "partners",
    "sales",
    "purchasing",
    "finance",
    "organizer",
    "portal",
];

/// The composition root's own tables.
pub const SYSTEM_MIGRATIONS: ModuleMigrations = ModuleMigrations {
    module: "system",
    steps: &[
        (
            1,
            "CREATE TABLE system_settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) STRICT;",
        ),
        (
            2,
            // Hub stage 4: what Studio keeps to work with the server. These
            // tables are this PC's own state: a project file, a backup's
            // restore and the server never carry them.
            "-- Which projects this PC holds (checked out), at which server
            -- version, and whether they changed since the last check-in.
            CREATE TABLE sync_projects (
                project_id TEXT PRIMARY KEY NOT NULL,
                held INTEGER NOT NULL DEFAULT 0 CHECK (held IN (0, 1)),
                base_version INTEGER NOT NULL DEFAULT 0,
                dirty INTEGER NOT NULL DEFAULT 0 CHECK (dirty IN (0, 1)),
                read_only_version INTEGER,
                conflict_of TEXT
            ) STRICT;
            -- What the server still has to hear, sent in id order. `scope`
            -- is the wristband or project an item is about: a failed item
            -- holds back its own scope, never the others.
            CREATE TABLE sync_outbox (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                key TEXT NOT NULL UNIQUE,
                kind TEXT NOT NULL,
                scope TEXT NOT NULL,
                body TEXT NOT NULL,
                state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'failed')),
                created_at_ms INTEGER NOT NULL,
                attempts INTEGER NOT NULL DEFAULT 0,
                retries INTEGER NOT NULL DEFAULT 0,
                last_error TEXT
            ) STRICT;
            -- The sheets the server reserves for each wristband, as of the
            -- last sync: what Generate may use while offline.
            CREATE TABLE sync_reserved (
                wristband_id TEXT PRIMARY KEY NOT NULL,
                material TEXT NOT NULL,
                sheets INTEGER NOT NULL,
                synced_at_ms INTEGER NOT NULL
            ) STRICT;
            -- Generate runs between taking their sheets and publishing their
            -- files. One still here at start never finished: its sheets go back.
            CREATE TABLE sync_pending_takes (
                run_key TEXT PRIMARY KEY NOT NULL,
                wristband_id TEXT NOT NULL,
                started_at_ms INTEGER NOT NULL
            ) STRICT;",
        ),
        (
            3,
            // Whether the material is followed in sheets (otherwise nothing
            // limits printing offline).
            "ALTER TABLE sync_reserved ADD COLUMN tracked INTEGER NOT NULL DEFAULT 1;",
        ),
    ],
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
    verify_schema_shape(conn, modules)?;
    Ok(applied)
}

/// Every schema object the compiled migrations produce, built on a scratch
/// in-memory database. Claimed `schema_migrations` versions alone are not
/// proof the DDL exists: an extracted database can claim the maximum
/// version for every module while carrying shaped tables, views, or
/// triggers, and migration would then skip every step. Comparing against
/// the compiled shape catches that; extra tables from retired modules are
/// tolerated, extra triggers/views are not (valid migrations make none).
fn verify_schema_shape(conn: &Connection, modules: &[ModuleMigrations]) -> Result<(), DbError> {
    let expected_conn = Connection::open_in_memory()?;
    expected_conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            module TEXT NOT NULL,
            version INTEGER NOT NULL,
            applied_at_ms INTEGER NOT NULL,
            PRIMARY KEY (module, version)
        ) STRICT;",
    )?;
    for module in modules {
        for &(_, sql) in module.steps {
            expected_conn.execute_batch(sql)?;
        }
    }
    fn shape(conn: &Connection) -> Result<BTreeSet<(String, String, String, String)>, DbError> {
        let mut stmt = conn.prepare(
            "SELECT type, name, tbl_name, COALESCE(sql, '') FROM sqlite_master \
             WHERE name NOT LIKE 'sqlite_%' ORDER BY type, name",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
    let expected = shape(&expected_conn)?;
    let actual = shape(conn)?;
    let missing = expected.difference(&actual).next().is_some();
    let rogue = actual
        .iter()
        .filter(|(kind, _, _, _)| kind == "trigger" || kind == "view")
        .any(|object| !expected.contains(object));
    if missing || rogue {
        return Err(DbError::SchemaMismatch);
    }
    Ok(())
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
        if RETIRED_MODULES.contains(&applied.module.as_str()) {
            continue;
        }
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
