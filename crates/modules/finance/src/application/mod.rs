pub(crate) mod accounts;
mod cash_bank;
pub(crate) mod dto;
pub(crate) mod error;
mod expenses;
mod journal;

use kemxtri_kernel::{clock::Clock, uuid::Uuid};
use rusqlite::Connection;

use crate::{FinanceError, domain, infrastructure::atomically};

/// Finance use cases on the caller's connection. Savepoints compose with an outer transaction.
pub struct Finance<'a> {
    conn: &'a Connection,
    clock: &'a dyn Clock,
    utc_offset_minutes: i32,
}

impl<'a> Finance<'a> {
    /// The offset is minutes east of UTC, used when assigning document numbers.
    pub fn new(conn: &'a Connection, clock: &'a dyn Clock, utc_offset_minutes: i32) -> Self {
        Self {
            conn,
            clock,
            utc_offset_minutes,
        }
    }

    fn year(&self) -> Result<i32, FinanceError> {
        domain::local_year(self.clock.now_unix_ms(), self.utc_offset_minutes)
    }

    fn atomically<T>(
        &self,
        operation: impl FnOnce() -> Result<T, FinanceError>,
    ) -> Result<T, FinanceError> {
        atomically(self.conn, operation)
    }
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}
