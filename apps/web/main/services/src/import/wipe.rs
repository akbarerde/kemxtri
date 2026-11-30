//! `import --wipe`: empties the module schemas of an earlier import so the
//! import can run again. Accounts and the system schema are left alone.

use std::path::Path;

use kemxtri_postgres::{Pool, run};

use super::{Args, IMPORT_USER};
use crate::services;

/// `changed_by` values of rows that are not somebody's work: the import's
/// own rows and what the migrations seed.
const NOT_WORK: &[&str] = &[IMPORT_USER, "system"];

/// Drops and forgets the module schemas (the caller migrates again).
///
/// The host of `database_url` must be local unless
/// `--i-understand-this-is-the-live-server` is given. A tunnel to the live
/// server looks local, so as a second guard the wipe refuses when any row was
/// written by a person (`changed_by` other than the import or the seeds).
pub async fn wipe(
    pool: &Pool,
    database_url: &str,
    files_dir: &Path,
    args: &Args,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let host = url::Url::parse(database_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]" | "::1");
    if !local && !args.live_server {
        return Err(format!(
            "--wipe refused: {host} is not a local database. Add --i-understand-this-is-the-live-server if you mean it."
        )
        .into());
    }
    let modules: Vec<(&'static str, &'static str)> = services::migrations()
        .iter()
        .map(|module| (module.module, module.schema))
        .collect();
    let schemas: Vec<String> = modules
        .iter()
        .map(|(_, schema)| (*schema).to_owned())
        .collect();
    let names: Vec<String> = modules
        .iter()
        .map(|(module, _)| (*module).to_owned())
        .collect();
    let work = run(pool, {
        let schemas = schemas.clone();
        move |tx| {
            // Tables that exist (a first run has none yet) and record who wrote them.
            let mut found = Vec::new();
            for row in tx.query(
                "SELECT table_schema, table_name FROM information_schema.columns
                 WHERE column_name = 'changed_by' AND table_schema = ANY($1)",
                &[&schemas],
            )? {
                let (schema, table): (String, String) = (row.try_get(0)?, row.try_get(1)?);
                let others = tx
                    .query_one(
                        &format!(
                            "SELECT EXISTS(SELECT 1 FROM \"{schema}\".\"{table}\" WHERE changed_by <> ALL($1))"
                        ),
                        &[&NOT_WORK.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()],
                    )?
                    .try_get::<_, bool>(0)?;
                if others {
                    found.push(format!("{schema}.{table}"));
                }
            }
            Ok(found)
        }
    })
    .await?;
    if !work.is_empty() {
        return Err(format!(
            "--wipe refused: {} was written by people, not by the import. Nothing was changed.",
            work.join(", ")
        )
        .into());
    }
    run(pool, {
        let schemas = schemas.clone();
        move |tx| {
            for schema in &schemas {
                tx.batch(&format!("DROP SCHEMA IF EXISTS \"{schema}\" CASCADE"))?;
            }
            tx.execute(
                "DELETE FROM public.schema_migrations WHERE module = ANY($1)",
                &[&names],
            )?;
            Ok(())
        }
    })
    .await?;
    // Bundles of the wiped run are unreferenced now.
    if let Ok(entries) = std::fs::read_dir(files_dir.join("bundles")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".kemxtri") || name.starts_with(".part-") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    println!("Wiped the module schemas: {}", schemas.join(", "));
    Ok(())
}
