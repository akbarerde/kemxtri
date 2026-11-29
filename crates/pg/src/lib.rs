pub mod error;
mod migrations;
mod pool;
mod tx;

pub use migrations::{AppliedMigration, ModuleMigrations, SYSTEM_MIGRATIONS, migrate};
pub use pool::{DbError, Pool};
pub use tx::{Tx, run};

fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
