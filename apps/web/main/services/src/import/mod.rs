//! `kemxtri-server import`: copies today's data from a SQLite file (a backup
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

pub use wipe::wipe;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::{auth, config::Config};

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

const USAGE: &str = "Usage: kemxtri-server import|verify --sqlite <copy.db> [--modules all|partners,studio,codes,inventory,sales,purchasing,finance,organizer] \
[--assets <copy of the assets folder>] [--owner-email <email> --owner-name <name>] [--seed-studio <new folder>] \
[--wipe [--i-understand-this-is-the-live-server]]";

pub struct Args {
    sqlite: PathBuf,
    modules: Option<Vec<String>>,
    assets: Option<PathBuf>,
    owner: Option<(String, String)>,
    seed_studio: Option<PathBuf>,
    pub wipe: bool,
    pub live_server: bool,
}

impl Args {
    /// Parses the flags of `import` (see [`USAGE`]).
    pub fn parse(args: &[String]) -> Result<Self, String> {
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
                        "--modules" if modules.is_none() => {
                            modules = (value != "all").then(|| {
                                value
                                    .split(',')
                                    .map(|name| name.trim().to_owned())
                                    .collect()
                            });
                        }
                        _ => return Err(USAGE.into()),
                    }
                }
            }
        }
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
        std::fs::write(&json, serde_json::to_vec_pretty(self).unwrap_or_default())?;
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
    if let Some(assets) = &args.assets {
        refuse_real_data(assets)?;
    }
    // Modules always run in `MODULES` order (each one reads what the
    // earlier ones wrote), whatever order `--modules` lists them in.
    let selected: Vec<&'static Module> = match &args.modules {
        None => MODULES.iter().collect(),
        Some(names) => {
            if let Some(name) = names
                .iter()
                .find(|name| !MODULES.iter().any(|module| module.name == name.as_str()))
            {
                return Err(format!("Unknown module “{name}”.").into());
            }
            MODULES
                .iter()
                .filter(|module| names.iter().any(|name| name == module.name))
                .collect()
        }
    };
    let names: Vec<&'static str> = selected.iter().map(|module| module.name).collect();
    let has_studio = names.contains(&"studio");
    if args.seed_studio.is_some() && !has_studio {
        return Err("--seed-studio needs the studio module.".into());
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

    let written: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
    let report: Arc<Mutex<Option<Report>>> = Arc::default();
    let password: Arc<Mutex<Option<String>>> = Arc::default();
    let files_dir = config.files_dir.clone();
    let seed_dir = args.seed_studio.clone();
    let sqlite = args.sqlite.clone();
    let owner = args.owner.clone();
    let assets = args.assets.clone();
    let today = time::OffsetDateTime::now_utc().date();

    let outcome = run(pool, {
        let (written, report, password) = (written.clone(), report.clone(), password.clone());
        let (files_dir, names) = (files_dir.clone(), names.clone());
        move |tx| {
            let src = Connection::open_with_flags(&sqlite, OpenFlags::SQLITE_OPEN_READ_ONLY)
                .map_err(ImportError::from)?;
            let audit = Audit::new(IMPORT_USER, SystemClock.now_unix_ms());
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
            if let Some((email, name)) = &owner {
                let (email, name) = auth::owner_details(email, name)
                    .map_err(ImportError::Refused)?;
                *password.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(auth::insert_owner(tx, &email, &name)?.ok_or_else(|| {
                        ImportError::Refused("An account with this email already exists.".into())
                    })?);
            }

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
            let done = Report {
                generated_at: format!("{:?}", time::OffsetDateTime::now_utc()),
                sqlite: sqlite.display().to_string(),
                modules: names.iter().map(|name| (*name).to_owned()).collect(),
                ok: differences == 0,
                differences,
                imported: counts
                    .iter()
                    .flat_map(|count| {
                        count
                            .tables
                            .iter()
                            .map(|(table, rows)| (count.module.to_owned(), (*table).to_owned(), *rows))
                    })
                    .collect(),
                skipped,
                lines,
            };
            *report.lock().unwrap_or_else(|e| e.into_inner()) = Some(done);
            if differences > 0 {
                return Err(ImportError::Refused(format!(
                    "The verification found {differences} difference(s); nothing was imported."
                ))
                .into());
            }
            if let (Some(dir), Some(plan)) = (&seed_dir, &plan) {
                seed::seed_studio(dir, plan, assets.as_deref())?;
            }
            Ok(())
        }
    })
    .await;

    let date = today.to_string();
    let taken = report.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Err(error) = outcome {
        // Rolled back: take back what the run put outside the database.
        for file in written.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            let _ = std::fs::remove_file(file);
        }
        if let Some(dir) = &args.seed_studio {
            let _ = std::fs::remove_dir_all(dir);
        }
        if let Some(taken) = taken.filter(|report| !report.ok) {
            for line in taken.lines.iter().filter(|line| !line.equal).take(20) {
                eprintln!("DIFF {}: old {} / new {}", line.check, line.old, line.new);
            }
            match taken.write(&args.sqlite, "import", &date) {
                Ok((_, text)) => eprintln!("Report: {}", text.display()),
                Err(error) => eprintln!("Could not write verification report: {error}"),
            }
        }
        return Err(Box::new(error));
    }

    let Some(taken) = taken else {
        return Ok(());
    };
    for (module, table, rows) in &taken.imported {
        println!("{module}: {table} {rows}");
    }
    for skip in &taken.skipped {
        println!("skipped {}: {} ({})", skip.what, skip.rows, skip.reason);
    }
    println!(
        "Verification: {} lines compared, {} differences",
        taken.lines.len(),
        taken.differences
    );
    if let Some(password) = password.lock().unwrap_or_else(|e| e.into_inner()).take()
        && let Some((email, _)) = &args.owner
    {
        println!("Owner created for {email}\nPassword: {password}");
    }
    let (json, text) = taken
        .write(&args.sqlite, "import", &date)
        .map_err(|error| {
            format!("Import committed, but the report could not be written: {error}")
        })?;
    println!("Report: {}\nReport: {}", json.display(), text.display());
    Ok(())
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

/// `kemxtri-server verify-files`: every bundle the directory knows has its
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
        if !path.is_file() || studio::sha256_of(&path)? != (sha.clone(), *size as u64) {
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

/// `kemxtri-server verify --sqlite <copy.db> [--modules …]`: the same
/// comparison as the import's, run on a database as it is now (for example
/// one restored from a backup), changing nothing. Exit code 0 only when
/// every line is equal.
pub async fn run_verify(
    pool: &Pool,
    config: &Config,
    args: Args,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    refuse_real_data(&args.sqlite)?;
    let names: Vec<&'static str> = MODULES
        .iter()
        .filter(|module| {
            args.modules
                .as_ref()
                .is_none_or(|names| names.iter().any(|name| name == module.name))
        })
        .map(|module| module.name)
        .collect();
    let today = time::OffsetDateTime::now_utc().date();
    let (sqlite, files_dir) = (args.sqlite.clone(), config.files_dir.clone());
    let modules = names.clone();
    let (lines, skipped) = run(pool, move |tx| {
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
