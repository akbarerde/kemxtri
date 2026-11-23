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
    vec![SYSTEM_MIGRATIONS]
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
/// steps applied by this call.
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

#[cfg(test)]
mod tests {
    use super::*;
    use kemxtri_kernel::clock::FixedClock;
    use rusqlite::Connection;

    const ALPHA_OK: ModuleMigrations = ModuleMigrations {
        module: "alpha",
        steps: &[
            (1, "CREATE TABLE alpha_a (x INTEGER) STRICT;"),
            (2, "CREATE TABLE alpha_b (x INTEGER) STRICT;"),
        ],
    };

    fn table_exists(c: &Connection, name: &str) -> bool {
        c.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [name],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            == 1
    }

    #[test]
    fn open_database_creates_missing_dirs_and_sets_pragmas() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp
            .path()
            .join("Kemxtri Data")
            .join("nested")
            .join("kemxtri.db");
        let c = open_database(&path).unwrap();
        assert!(path.exists());
        assert_eq!(
            c.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "wal"
        );
        assert_eq!(
            c.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            c.query_row("PRAGMA busy_timeout", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            5000
        );
    }

    #[test]
    fn migrate_applies_pending_steps_once() {
        let tmp = tempfile::tempdir().unwrap();
        let mut c = open_database(&tmp.path().join("k.db")).unwrap();
        let first = migrate(&mut c, &[ALPHA_OK], &FixedClock(1)).unwrap();
        assert_eq!(
            first,
            vec![
                AppliedMigration {
                    module: "alpha".into(),
                    version: 1
                },
                AppliedMigration {
                    module: "alpha".into(),
                    version: 2
                },
            ]
        );
        assert!(
            migrate(&mut c, &[ALPHA_OK], &FixedClock(2))
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            applied_migrations(&c).unwrap(),
            vec![AppliedMigration {
                module: "alpha".into(),
                version: 2
            }]
        );
    }

    #[test]
    fn failed_step_rolls_back_and_is_not_recorded() {
        const BROKEN: ModuleMigrations = ModuleMigrations {
            module: "alpha",
            steps: &[
                (1, "CREATE TABLE alpha_a (x INTEGER) STRICT;"),
                (
                    2,
                    "CREATE TABLE alpha_c (x INTEGER) STRICT; THIS IS NOT SQL;",
                ),
            ],
        };
        let tmp = tempfile::tempdir().unwrap();
        let mut c = open_database(&tmp.path().join("k.db")).unwrap();
        assert!(matches!(
            migrate(&mut c, &[BROKEN], &FixedClock(1)),
            Err(DbError::Sqlite(_))
        ));
        assert!(table_exists(&c, "alpha_a"));
        assert!(!table_exists(&c, "alpha_c"));
        assert_eq!(
            applied_migrations(&c).unwrap(),
            vec![AppliedMigration {
                module: "alpha".into(),
                version: 1
            }]
        );
    }

    #[test]
    fn rejects_out_of_order_versions_before_applying_anything() {
        const BAD: ModuleMigrations = ModuleMigrations {
            module: "alpha",
            steps: &[
                (2, "CREATE TABLE alpha_a (x INTEGER) STRICT;"),
                (1, "CREATE TABLE alpha_b (x INTEGER) STRICT;"),
            ],
        };
        let tmp = tempfile::tempdir().unwrap();
        let mut c = open_database(&tmp.path().join("k.db")).unwrap();
        assert!(matches!(
            migrate(&mut c, &[BAD], &FixedClock(1)),
            Err(DbError::InvalidMigrationOrder { version: 2, .. })
        ));
        assert!(!table_exists(&c, "alpha_a"));
    }

    #[test]
    fn second_connection_can_read_while_first_is_open() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("k.db");
        let mut first = open_database(&path).unwrap();
        migrate(&mut first, &all_migrations(), &FixedClock(1)).unwrap();
        let second = open_database(&path).unwrap();
        assert_eq!(
            applied_migrations(&second).unwrap(),
            vec![AppliedMigration {
                module: "system".into(),
                version: 1
            }]
        );
    }
}
