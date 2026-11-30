//! `kemxtri-server import`: copies each ERP module's tables from a SQLite
//! file (a copy of Console's `kemxtri.db`) into PostgreSQL.
//!
//! The source is opened read-only, and a path inside `%APPDATA%\KEMXTRI` is
//! refused: the real data is imported only from a backup copy. A module is
//! refused when its PostgreSQL tables already hold rows. Everything runs in
//! one transaction, so a failed import changes nothing.

mod codes;
mod copy;
mod finance;
mod inventory;
mod organizer;
mod partners;
mod purchasing;
mod sales;
mod studio;

use std::path::{Path, PathBuf};

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{Audit, Pool, Tx, error::CommandError, run};
use rusqlite::{Connection, OpenFlags};

/// The user recorded in `changed_by` of imported rows.
pub const IMPORT_USER: &str = "import";

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("PostgreSQL error: {0}")]
    Postgres(#[from] postgres::Error),
    #[error("{0}")]
    Refused(String),
}

impl From<ImportError> for CommandError {
    fn from(error: ImportError) -> Self {
        CommandError::database(error.to_string())
    }
}

/// Rows copied per table of one module.
pub struct ImportCount {
    pub module: &'static str,
    pub tables: Vec<(&'static str, u64)>,
}

type ImportFn = fn(&Connection, &Tx<'_>, &Audit) -> Result<ImportCount, ImportError>;

struct Module {
    name: &'static str,
    /// The PostgreSQL tables the import fills, each with a condition naming
    /// the rows that count as content: all must be empty first.
    tables: &'static [(&'static str, &'static str)],
    import: ImportFn,
}

/// Modules in dependency order.
const MODULES: &[Module] = &[
    Module {
        name: "partners",
        tables: partners::TABLES,
        import: partners::import_partners,
    },
    Module {
        name: "studio",
        tables: studio::TABLES,
        import: studio::import_studio,
    },
    Module {
        name: "codes",
        tables: codes::TABLES,
        import: codes::import_codes,
    },
    Module {
        name: "inventory",
        tables: inventory::TABLES,
        import: inventory::import_inventory,
    },
    Module {
        name: "sales",
        tables: sales::TABLES,
        import: sales::import_sales,
    },
    Module {
        name: "purchasing",
        tables: purchasing::TABLES,
        import: purchasing::import_purchasing,
    },
    Module {
        name: "finance",
        tables: finance::TABLES,
        import: finance::import_finance,
    },
    Module {
        name: "organizer",
        tables: organizer::TABLES,
        import: organizer::import_organizer,
    },
];

const USAGE: &str = "Usage: kemxtri-server import --sqlite <copy.db> [--modules partners,studio,codes,inventory,sales,purchasing,finance,organizer]";

pub struct Args {
    sqlite: PathBuf,
    modules: Option<Vec<String>>,
}

impl Args {
    /// Parses `--sqlite <copy.db> [--modules a,b]`.
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut sqlite = None;
        let mut modules = None;
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let value = args.next().ok_or(USAGE)?;
            match flag.as_str() {
                "--sqlite" if sqlite.is_none() => sqlite = Some(PathBuf::from(value)),
                "--modules" if modules.is_none() => {
                    modules = Some(
                        value
                            .split(',')
                            .map(|name| name.trim().to_owned())
                            .collect(),
                    );
                }
                _ => return Err(USAGE.into()),
            }
        }
        Ok(Self {
            sqlite: sqlite.ok_or(USAGE)?,
            modules,
        })
    }
}

/// Runs the import and prints `module: table rows` per table.
pub async fn run_import(
    pool: &Pool,
    args: Args,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    refuse_real_data(&args.sqlite)?;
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
    let path = args.sqlite;
    let counts = run(pool, move |tx| {
        let src = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(ImportError::from)?;
        let audit = Audit::new(IMPORT_USER, SystemClock.now_unix_ms());
        let mut counts = Vec::new();
        for module in selected {
            for (table, content) in module.tables {
                let filled = tx
                    .query_one(
                        &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE {content})"),
                        &[],
                    )?
                    .try_get::<_, bool>(0)?;
                if filled {
                    return Err(ImportError::Refused(format!(
                        "{table} already holds rows; import into an empty database."
                    ))
                    .into());
                }
            }
            counts.push((module.import)(&src, tx, &audit)?);
        }
        Ok(counts)
    })
    .await?;
    for count in counts {
        for (table, rows) in count.tables {
            println!("{}: {table} {rows}", count.module);
        }
    }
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
