//! Coordinates publishing and removing content-addressed project bundles.

use std::{fs, io, path::Path};

use kemxtri_postgres::{Pool, Tx, error::CommandError, run};

pub(crate) fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Two projects (or an import and a check-in) may share the same bytes.
/// Hold this lock through commit when publishing or removing their file.
pub(crate) fn lock(tx: &Tx<'_>, sha: &str) -> Result<(), postgres::Error> {
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1, 4209))",
        &[&sha],
    )?;
    Ok(())
}

pub(crate) async fn remove_unreferenced(
    pool: &Pool,
    dir: &Path,
    mut hashes: Vec<String>,
) -> Result<(), CommandError> {
    if hashes.is_empty() {
        return Ok(());
    }
    hashes.sort_unstable();
    hashes.dedup();
    let dir = dir.to_owned();
    run(pool, move |tx| {
        // The wipe takes a table lock before any file locks, too.
        tx.batch("LOCK TABLE studio.bundles IN ACCESS SHARE MODE")?;
        for sha in hashes {
            if !is_sha256(&sha) {
                continue;
            }
            lock(tx, &sha)?;
            if tx
                .query_opt(
                    "SELECT 1 FROM studio.bundles WHERE sha256 = $1 LIMIT 1",
                    &[&sha],
                )?
                .is_none()
            {
                match fs::remove_file(dir.join(format!("{sha}.kemxtri"))) {
                    Ok(()) => {}
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(CommandError::storage_failure(e)),
                }
            }
        }
        Ok(())
    })
    .await
}
