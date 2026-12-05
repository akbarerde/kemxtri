//! The importing PC's Studio store, made from the same copy.
//!
//! It holds every project's rows (Studio's own migrations, then the copied
//! tables) and the artwork files, with each project marked as a read-only
//! view of the bundle version the import checked in: nothing is held, so the
//! first edit goes through a check-out like any other.

use std::fs;
use std::path::Path;

use kemxtri_kernel::clock::SystemClock;
use kemxtri_kernel::portable::Owner;
use kemxtri_project_file::db::{all_migrations, migrate, open_database};
use kemxtri_project_file::{attach, copy_rows, detach, tables};

use super::{ImportError, studio::Plan};

fn refused(error: impl std::fmt::Display) -> ImportError {
    ImportError::Refused(format!("Seeding the Studio store failed: {error}"))
}

/// Writes `kemxtri.db` and `assets/` into `dir` (a new folder).
pub(super) fn seed_studio(
    dir: &Path,
    plan: &Plan,
    assets: Option<&Path>,
) -> Result<(), ImportError> {
    fs::create_dir_all(dir.join("assets")).map_err(refused)?;
    let mut conn = open_database(&dir.join("kemxtri.db")).map_err(refused)?;
    migrate(&mut conn, &all_migrations(), &SystemClock).map_err(refused)?;
    attach(&conn, &plan.work_path, "src").map_err(refused)?;
    let copied = (|| -> Result<(), ImportError> {
        for built in &plan.bundles {
            let wristbands: Vec<String> = {
                let mut statement = plan.work.prepare(
                    "SELECT id FROM projects_wristbands WHERE project_id = ?1 ORDER BY id",
                )?;
                statement
                    .query_map([&built.project_id], |row| row.get(0))?
                    .collect::<Result<_, _>>()?
            };
            let project = std::slice::from_ref(&built.project_id);
            for table in tables() {
                let keys = match table.owner {
                    Owner::Project => project,
                    Owner::Wristband => wristbands.as_slice(),
                };
                copy_rows(&conn, "src", "main", &table, keys).map_err(refused)?;
            }
            conn.execute(
                "INSERT INTO sync_projects (project_id, held, base_version, dirty, read_only_version)
                 VALUES (?1, 0, 1, 0, 1)",
                [&built.project_id],
            )?;
        }
        Ok(())
    })();
    let _ = detach(&conn, "src");
    copied?;
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
    drop(conn);
    if let Some(assets) = assets {
        for built in &plan.bundles {
            for name in &built.assets {
                fs::copy(assets.join(name), dir.join("assets").join(name)).map_err(refused)?;
            }
        }
    }
    Ok(())
}
