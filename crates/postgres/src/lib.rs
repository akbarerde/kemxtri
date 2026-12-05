mod audit;
pub mod error;
mod migrations;
mod pool;
mod tx;

pub use audit::{
    Audit, expected_version, is_check_violation, is_foreign_key_violation, is_unique_violation,
};
pub use migrations::{
    AppliedMigration, ModuleMigrations, SYSTEM_MIGRATIONS, migrate, require_current,
};
pub use pool::{DbError, Pool};
pub use tx::{Tx, run};

fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
