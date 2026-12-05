//! `kemxtri-core-api import`: copies today's data from a SQLite file (a backup
//! copy of Console's `kemxtri.db`) into PostgreSQL and proves it arrived.
//!
//! - The source is opened read-only, and a path inside `%APPDATA%\KEMXTRI`
//!   (the database or the artwork folder) is refused: the real data is
//!   imported only from a copy.
//! - A module is refused when its PostgreSQL tables already hold rows.
//! - Everything runs in **one transaction**, the verification report
//!   included: when any line differs the transaction is rolled back, the
//!   bundle files written to the file store are removed again, and the
//!   report (still written next to the copy) says what differed. A failed
//!   import leaves the target as it was.
//! - `--wipe` empties the module schemas of a previous import first.

mod codes;
mod copy;
mod finance;
mod inventory;
mod organizer;
mod partners;
mod purchasing;
mod sales;
mod seed;
mod studio;
mod verify;
mod wipe;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::{auth, bundle_store, config::Config};

/// The user recorded in `changed_by` of imported rows.
pub const IMPORT_USER: &str = "import";

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("PostgreSQL error: {}", describe(.0))]
    Postgres(#[from] postgres::Error),
    #[error("{0}")]
    Refused(String),
}

/// What PostgreSQL says about a failed statement (the plain `Display` of the
/// driver's error is only "db error").
fn describe(error: &postgres::Error) -> String {
    match error.as_db_error() {
        Some(db) => {
            let mut text = db.message().to_owned();
            if let Some(table) = db.table() {
                text.push_str(&format!(" (table {table}"));
                if let Some(constraint) = db.constraint() {
                    text.push_str(&format!(", constraint {constraint}"));
                }
                text.push(')');
            }
            if let Some(detail) = db.detail() {
                text.push_str(&format!(" — {detail}"));
            }
            text
        }
        None => error.to_string(),
    }
}

impl From<ImportError> for CommandError {
    fn from(error: ImportError) -> Self {
        CommandError::database(error.to_string())
    }
}

/// Rows of the source that were left out on purpose, and why. Nothing is
/// left out without a line here.
#[derive(Debug, Clone, Serialize)]
pub struct Skipped {
    pub what: String,
    pub rows: u64,
    pub reason: String,
}

/// Rows copied per table of one module.
pub struct ImportCount {
    pub module: &'static str,
    pub tables: Vec<(&'static str, u64)>,
    pub skipped: Vec<Skipped>,
}

type ImportFn = fn(&Connection, &Tx<'_>, &Audit) -> Result<ImportCount, ImportError>;

struct Module {
    name: &'static str,
    /// The PostgreSQL tables the import fills, each with a condition naming
    /// the rows that count as content: all must be empty first.
    tables: &'static [(&'static str, &'static str)],
    /// `None` for the Studio module, which also needs the file store.
    import: Option<ImportFn>,
}

/// Modules in dependency order: the studio directory comes before inventory,
/// because the reservations are rebuilt from the wristbands.
const MODULES: &[Module] = &[
    Module {
        name: "partners",
        tables: partners::TABLES,
        import: Some(partners::import_partners),
    },
    Module {
        name: "studio",
        tables: studio::TABLES,
        import: None,
    },
    Module {
        name: "codes",
        tables: codes::TABLES,
        import: Some(codes::import_codes),
    },
    Module {
        name: "inventory",
        tables: inventory::TABLES,
        import: Some(inventory::import_inventory),
    },
    Module {
        name: "sales",
        tables: sales::TABLES,
        import: Some(sales::import_sales),
    },
    Module {
        name: "purchasing",
        tables: purchasing::TABLES,
        import: Some(purchasing::import_purchasing),
    },
    Module {
        name: "finance",
        tables: finance::TABLES,
        import: Some(finance::import_finance),
    },
    Module {
        name: "organizer",
        tables: organizer::TABLES,
        import: Some(organizer::import_organizer),
    },
];

const USAGE: &str = "Usage: kemxtri-core-api import|verify --sqlite <copy.db> [--modules all|partners,studio,codes,inventory,sales,purchasing,finance,organizer] \
[--assets <copy of the assets folder>] [--owner-email <email> --owner-name <name>] [--seed-studio <new folder>] \
[--wipe [--i-understand-this-is-the-live-server]]";

pub struct Args {
    sqlite: PathBuf,
    modules: Vec<&'static Module>,
    assets: Option<PathBuf>,
    owner: Option<(String, String)>,
    seed_studio: Option<PathBuf>,
    wipe: bool,
    live_server: bool,
}

impl Args {
    /// Parses the flags of `import` (see [`USAGE`]).
    pub fn parse(args: &[String], verify: bool) -> Result<Self, String> {
        let mut sqlite = None;
        let mut modules = None;
        let mut assets = None;
        let mut email = None;
        let mut name = None;
        let mut seed_studio = None;
        let (mut wipe, mut live_server) = (false, false);
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            match flag.as_str() {
                "--wipe" if !wipe => wipe = true,
                "--i-understand-this-is-the-live-server" if !live_server => live_server = true,
                _ => {
                    let value = args.next().ok_or(USAGE)?;
                    match flag.as_str() {
                        "--sqlite" if sqlite.is_none() => sqlite = Some(PathBuf::from(value)),
                        "--assets" if assets.is_none() => assets = Some(PathBuf::from(value)),
                        "--seed-studio" if seed_studio.is_none() => {
                            seed_studio = Some(PathBuf::from(value));
                        }
                        "--owner-email" if email.is_none() => email = Some(value.clone()),
                        "--owner-name" if name.is_none() => name = Some(value.clone()),
                        "--modules" if modules.is_none() => modules = Some(value.as_str()),
                        _ => return Err(USAGE.into()),
                    }
                }
            }
        }
        if verify
            && (assets.is_some()
                || email.is_some()
                || name.is_some()
                || seed_studio.is_some()
                || wipe
                || live_server)
        {
            return Err(
                "Usage: kemxtri-core-api verify --sqlite <copy.db> [--modules all|<list>]".into(),
            );
        }
        let modules = match modules {
            None | Some("all") => MODULES.iter().collect(),
            Some(list) => {
                let names: Vec<_> = list.split(',').map(str::trim).collect();
                if let Some(name) = names
                    .iter()
                    .find(|name| !MODULES.iter().any(|m| m.name == **name))
                {
                    return Err(format!("Unknown module “{name}”."));
                }
                MODULES.iter().filter(|m| names.contains(&m.name)).collect()
            }
        };
        let owner = match (email, name) {
            (Some(email), Some(name)) => {
                auth::owner_details(&email, &name)?;
                Some((email, name))
            }
            (None, None) => None,
            _ => return Err("--owner-email and --owner-name go together.".into()),
        };
        Ok(Self {
            sqlite: sqlite.ok_or(USAGE)?,
            modules,
            assets,
            owner,
            seed_studio,
            wipe,
            live_server,
        })
    }
}

/// What the run found, written next to the copy.
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Report {
    generated_at: String,
    sqlite: String,
    modules: Vec<String>,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    differences: usize,
    imported: Vec<(String, String, u64)>,
    skipped: Vec<Skipped>,
    lines: Vec<verify::Line>,
}

impl Report {
    fn text(&self) -> String {
        let mut out = format!(
            "KEMXTRI import report\nGenerated: {}\nSource: {}\nModules: {}\nResult: {} ({} differences, {} lines compared)\n\n",
            self.generated_at,
            self.sqlite,
            self.modules.join(", "),
            if self.ok { "OK" } else { "STOPPED" },
            self.differences,
            self.lines.len(),
        );
        if let Some(error) = &self.error {
            out.push_str(&format!("Error: {error}\n\n"));
        }
        out.push_str("Imported rows\n");
        for (module, table, rows) in &self.imported {
            out.push_str(&format!("  {module}.{table}: {rows}\n"));
        }
        out.push_str("\nSkipped on purpose\n");
        if self.skipped.is_empty() {
            out.push_str("  nothing\n");
        }
        for skip in &self.skipped {
            out.push_str(&format!(
                "  {}: {} row(s) — {}\n",
                skip.what, skip.rows, skip.reason
            ));
        }
        out.push_str("\nDifferences\n");
        if self.differences == 0 {
            out.push_str("  none\n");
        }
        for line in self.lines.iter().filter(|line| !line.equal) {
            out.push_str(&format!(
                "  DIFF  {}\n        old: {}\n        new: {}\n",
                line.check, line.old, line.new
            ));
        }
        out.push_str("\nAll lines (old | new)\n");
        for line in &self.lines {
            out.push_str(&format!(
                "  {}  {}  {} | {}\n",
                if line.equal { "ok  " } else { "DIFF" },
                line.check,
                line.old,
                line.new
            ));
        }
        out
    }

    fn write(&self, sqlite: &Path, stem: &str, date: &str) -> std::io::Result<(PathBuf, PathBuf)> {
        let dir = sqlite.parent().unwrap_or_else(|| Path::new("."));
        let json = dir.join(format!("{stem}-report-{date}.json"));
        let text = dir.join(format!("{stem}-report-{date}.txt"));
        std::fs::write(&json, serde_json::to_vec_pretty(self)?)?;
        std::fs::write(&text, self.text())?;
        Ok((json, text))
    }
}

/// Runs the import, writes the report and prints a summary.
pub async fn run_import(
    pool: &Pool,
    config: &Config,
    args: Args,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    refuse_real_data(&args.sqlite)?;
    let today = time::OffsetDateTime::now_utc().date();
    let sqlite = args.sqlite.clone();
    let report = Arc::new(Mutex::new(Report {
        generated_at: format!("{:?}", time::OffsetDateTime::now_utc()),
        sqlite: sqlite.display().to_string(),
        modules: args.modules.iter().map(|m| m.name.to_owned()).collect(),
        ..Default::default()
    }));
    let outcome = apply_import(pool, config, args, today, report.clone()).await;
    let mut report = report.lock().unwrap_or_else(|e| e.into_inner());
    report.ok = outcome.is_ok();
    report.error = outcome.as_ref().err().map(ToString::to_string);
    if report.ok {
        for (module, table, rows) in &report.imported {
            println!("{module}: {table} {rows}");
        }
        for skip in &report.skipped {
            println!("skipped {}: {} ({})", skip.what, skip.rows, skip.reason);
        }
        println!(
            "Verification: {} lines compared, {} differences",
            report.lines.len(),
            report.differences
        );
    } else {
        for line in report.lines.iter().filter(|line| !line.equal).take(20) {
            eprintln!("DIFF {}: old {} / new {}", line.check, line.old, line.new);
        }
    }
    match report.write(&sqlite, "import", &today.to_string()) {
        Ok((json, text)) => println!("Report: {}\nReport: {}", json.display(), text.display()),
        Err(error) if outcome.is_ok() => {
            return Err(
                format!("Import committed, but the report could not be written: {error}").into(),
            );
        }
        Err(error) => eprintln!("Could not write verification report: {error}"),
    }
    outcome
}

async fn apply_import(
    pool: &Pool,
    config: &Config,
    args: Args,
    today: time::Date,
    report: Arc<Mutex<Report>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if let Some(assets) = &args.assets {
        refuse_real_data(assets)?;
    }
    // Modules always run in `MODULES` order (each one reads what the
    // earlier ones wrote), whatever order `--modules` lists them in.
    let selected = args.modules;
    if args.wipe {
        wipe::check_host(&config.database_url, args.live_server)?;
    }
    let names: Vec<&'static str> = selected.iter().map(|module| module.name).collect();
    let has_studio = names.contains(&"studio");
    if has_studio {
        refuse_real_destination(&config.files_dir)?;
    }
    if args.seed_studio.is_some() && !has_studio {
        return Err("--seed-studio needs the studio module.".into());
    }
    if let Some(dir) = &args.seed_studio {
        refuse_real_destination(dir)?;
    }
    if let Some(dir) = &args.seed_studio
        && dir.exists()
        && std::fs::read_dir(dir)?.next().is_some()
    {
        return Err(format!("{} is not empty; seed into a new folder.", dir.display()).into());
    }

    // The bundles need the artwork files: built (or refused) before any
    // database work.
    let plan = if has_studio {
        Some(studio::prepare(&args.sqlite, args.assets.as_deref())?)
    } else {
        None
    };

    let written: Arc<Mutex<Vec<String>>> = Arc::default();
    let files_dir = config.files_dir.clone();
    // Build the local store beside its destination. A failed or interrupted
    // import must never claim or remove the caller's directory.
    let staging = args
        .seed_studio
        .as_ref()
        .map(|dir| dir.with_file_name(format!(".kemxtri-seed-{}", uuid::Uuid::now_v7())));
    let seed_dir = staging.clone();
    let sqlite = args.sqlite.clone();
    let owner = args.owner.clone();
    let assets = args.assets.clone();

    let outcome = run(pool, {
        let written = written.clone();
        let (files_dir, names) = (files_dir.clone(), names.clone());
        move |tx| {
            let src = Connection::open_with_flags(&sqlite, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(ImportError::from)?;
            let audit = Audit::new(IMPORT_USER, SystemClock.now_unix_ms());
            audit.set_context(tx, "legacy_import")?;
            tx.batch("SELECT pg_advisory_xact_lock(4208)")?;
            if args.wipe {
                wipe::reset(tx, &names)?;
            }
            for module in &selected {
                for (table, content) in module.tables {
                    let filled = tx
                        .query_one(
                            &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {content})"),
                            &[],
                        )?
                        .try_get::<_, bool>(0)?;
                    if filled {
                        return Err(ImportError::Refused(format!(
                            "{table} already holds rows; import into an empty database (or use --wipe)."
                        ))
                        .into());
                    }
                }
            }
            let mut counts = Vec::new();
            for module in &selected {
                counts.push(match (module.import, &plan) {
                    (Some(import), _) => import(&src, tx, &audit)?,
                    (None, Some(plan)) => {
                        studio::import_studio(plan, tx, &audit, &files_dir, &written)?
                    }
                    (None, None) => unreachable!("the studio plan is built with the module"),
                });
            }
            let password = if let Some((email, name)) = &owner {
                let (email, name) = auth::owner_details(email, name)
                    .map_err(ImportError::Refused)?;
                Some(auth::insert_owner(tx, &email, &name)?.ok_or_else(|| {
                        ImportError::Refused("An account with this email already exists.".into())
                    })?)
            } else { None };

            let context = verify::Context {
                modules: &names,
                studio: plan.as_ref(),
                files_dir: &files_dir,
                today,
            };
            let (lines, verify_skipped) = verify::verify(&src, tx, &context)?;
            let differences = lines.iter().filter(|line| !line.equal).count();
            let mut skipped: Vec<Skipped> = counts
                .iter()
                .flat_map(|count| count.skipped.iter().cloned())
                .collect();
            for extra in verify_skipped {
                if !skipped.iter().any(|s| s.what == extra.what && s.reason == extra.reason) {
                    skipped.push(extra);
                }
            }
            {
                let mut report = report.lock().unwrap_or_else(|e| e.into_inner());
                report.differences = differences;
                report.imported = counts
                    .iter()
                    .flat_map(|count| {
                        count
                            .tables
                            .iter()
                            .map(|(table, rows)| (count.module.to_owned(), (*table).to_owned(), *rows))
                    })
                    .collect();
                report.skipped = skipped;
                report.lines = lines;
            }
            if differences > 0 {
                return Err(ImportError::Refused(format!(
                    "The verification found {differences} difference(s); nothing was imported."
                ))
                .into());
            }
            if let (Some(dir), Some(plan)) = (&seed_dir, &plan) {
                seed::seed_studio(dir, plan, assets.as_deref())?;
            }
            Ok(password)
        }
    })
    .await;

    let dir = files_dir.join("bundles");
    let password = match outcome {
        Ok(password) => password,
        Err(error) => {
            let hashes = std::mem::take(&mut *written.lock().unwrap_or_else(|e| e.into_inner()));
            if let Err(cleanup) = bundle_store::remove_unreferenced(pool, &dir, hashes).await {
                eprintln!("Could not clean up unused import files: {cleanup}");
            }
            if let Some(dir) = &staging {
                let _ = std::fs::remove_dir_all(dir);
            }
            return Err(Box::new(error));
        }
    };
    if let Some(password) = password
        && let Some((email, _)) = &args.owner
    {
        println!("Owner created for {email}\nPassword: {password}");
    }
    if let (Some(stage), Some(dir)) = (staging, args.seed_studio) {
        let publish = || -> std::io::Result<()> {
            if dir.exists() {
                std::fs::remove_dir(&dir)?;
            }
            std::fs::rename(&stage, &dir)
        };
        publish().map_err(|error| format!(
            "Import committed. The completed Studio store is at {}; could not move it to {}: {error}",
            stage.display(), dir.display()
        ))?;
    }
    if args.wipe && has_studio {
        match crate::backups::stored_files(&files_dir) {
            Ok(files) => {
                let hashes = files.into_iter().map(|f| f.sha256).collect();
                if let Err(e) = bundle_store::remove_unreferenced(pool, &dir, hashes).await {
                    eprintln!("Could not clean up files from the previous import: {e}");
                }
            }
            Err(e) => eprintln!("Could not list files from the previous import: {e}"),
        }
    }
    Ok(())
}

fn refuse_real_destination(path: &Path) -> Result<(), String> {
    let absolute = std::path::absolute(path).map_err(|e| e.to_string())?;
    let parent = absolute
        .ancestors()
        .find(|p| p.exists())
        .ok_or("No accessible parent directory")?;
    refuse_real_data(parent)
}

fn refuse_real_data(path: &Path) -> Result<(), String> {
    let path = path
        .canonicalize()
        .map_err(|error| format!("Cannot open {}: {error}", path.display()))?;
    if let Some(appdata) = std::env::var_os("APPDATA")
        && let Ok(real) = Path::new(&appdata).join("KEMXTRI").canonicalize()
        && path.starts_with(real)
    {
        return Err(
            "Refusing to read inside %APPDATA%\\KEMXTRI. Import from a backup copy.".into(),
        );
    }
    Ok(())
}

/// `kemxtri-core-api verify-files`: every bundle the directory knows has its
/// file in the store, whole (SHA-256 and size). Run it after copying the
/// import's bundle files to the server.
pub async fn verify_files(
    pool: &Pool,
    config: &Config,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let rows = run(pool, |tx| {
        tx.query(
            "SELECT project_id, version, sha256, size FROM studio.bundles ORDER BY 1, 2",
            &[],
        )?
        .iter()
        .map(|row| {
            Ok((
                row.try_get::<_, String>(0)?,
                row.try_get::<_, i64>(1)?,
                row.try_get::<_, String>(2)?,
                row.try_get::<_, i64>(3)?,
            ))
        })
        .collect::<Result<Vec<_>, postgres::Error>>()
        .map_err(CommandError::from)
    })
    .await?;
    let mut bad = Vec::new();
    for (project, version, sha, size) in &rows {
        let path = config
            .files_dir
            .join("bundles")
            .join(format!("{sha}.kemxtri"));
        if !bundle_store::is_sha256(sha)
            || !path.is_file()
            || studio::sha256_of(&path)? != (sha.clone(), *size as u64)
        {
            bad.push(format!("{project} v{version} ({sha})"));
        }
    }
    println!("Bundles: {}, damaged or missing: {}", rows.len(), bad.len());
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "These bundle files are missing or damaged:
  {}",
            bad.join(
                "
  "
            )
        )
        .into())
    }
}

/// `kemxtri-core-api verify --sqlite <copy.db> [--modules …]`: the same
/// comparison as the import's, run on a database as it is now (for example
/// one restored from a backup), changing nothing. Exit code 0 only when
/// every line is equal.
pub async fn run_verify(
    pool: &Pool,
    config: &Config,
    args: Args,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    refuse_real_data(&args.sqlite)?;
    let names: Vec<_> = args.modules.iter().map(|module| module.name).collect();
    let today = time::OffsetDateTime::now_utc().date();
    let (sqlite, files_dir) = (args.sqlite.clone(), config.files_dir.clone());
    let modules = names.clone();
    let (lines, skipped) = run(pool, move |tx| {
        tx.batch("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")?;
        let src = Connection::open_with_flags(&sqlite, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(ImportError::from)?;
        let context = verify::Context {
            modules: &modules,
            studio: None,
            files_dir: &files_dir,
            today,
        };
        Ok(verify::verify(&src, tx, &context)?)
    })
    .await?;
    let differences = lines.iter().filter(|line| !line.equal).count();
    let report = Report {
        generated_at: format!("{:?}", time::OffsetDateTime::now_utc()),
        sqlite: args.sqlite.display().to_string(),
        modules: names.iter().map(|name| (*name).to_owned()).collect(),
        ok: differences == 0,
        error: None,
        differences,
        imported: Vec::new(),
        skipped,
        lines,
    };
    let (_, text) = report.write(&args.sqlite, "verify", &today.to_string())?;
    for line in report.lines.iter().filter(|line| !line.equal).take(20) {
        eprintln!("DIFF {}: old {} / new {}", line.check, line.old, line.new);
    }
    println!(
        "Verification: {} lines compared, {} differences
Report: {}",
        report.lines.len(),
        differences,
        text.display()
    );
    if differences == 0 {
        Ok(())
    } else {
        Err(format!("The verification found {differences} difference(s).").into())
    }
}
