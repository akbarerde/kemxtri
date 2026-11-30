use std::cell::RefCell;

use postgres::{Row, Transaction, types::ToSql};

use crate::{Pool, error::CommandError, quote_identifier};

pub struct Tx<'a>(RefCell<Transaction<'a>>);

impl Tx<'_> {
    pub fn execute(
        &self,
        sql: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<u64, postgres::Error> {
        self.0.borrow_mut().execute(sql, params)
    }

    pub fn query(
        &self,
        sql: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Vec<Row>, postgres::Error> {
        self.0.borrow_mut().query(sql, params)
    }

    pub fn query_opt(
        &self,
        sql: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Option<Row>, postgres::Error> {
        self.0.borrow_mut().query_opt(sql, params)
    }

    pub fn query_one(
        &self,
        sql: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Row, postgres::Error> {
        self.0.borrow_mut().query_one(sql, params)
    }

    pub fn batch(&self, sql: &str) -> Result<(), postgres::Error> {
        self.0.borrow_mut().batch_execute(sql)
    }

    pub fn atomically<T, E: From<postgres::Error>>(
        &self,
        name: &str,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        let name = quote_identifier(name);
        self.batch(&format!("SAVEPOINT {name}"))?;
        let result = f().and_then(|value| {
            self.batch(&format!("RELEASE SAVEPOINT {name}"))?;
            Ok(value)
        });
        if result.is_err() {
            let _ = self.batch(&format!(
                "ROLLBACK TO SAVEPOINT {name}; RELEASE SAVEPOINT {name}"
            ));
        }
        result
    }
}

pub async fn run<T: Send + 'static>(
    pool: &Pool,
    f: impl FnOnce(&Tx<'_>) -> Result<T, CommandError> + Send + 'static,
) -> Result<T, CommandError> {
    let pool = pool.clone();
    tokio::task::spawn_blocking(move || {
        let mut connection = pool.connections.get().map_err(crate::DbError::from)?;
        let tx = Tx(RefCell::new(connection.transaction()?));
        let result = f(&tx);
        let tx = tx.0.into_inner();
        match result {
            Ok(value) => {
                tx.commit()?;
                Ok(value)
            }
            Err(error) => {
                if let Err(rollback) = tx.rollback() {
                    eprintln!("PostgreSQL rollback failed: {rollback}");
                }
                Err(error)
            }
        }
    })
    .await
    .map_err(CommandError::storage_failure)?
}
