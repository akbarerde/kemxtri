pub(crate) mod accounts;
mod cash_bank;
pub(crate) mod dto;
pub(crate) mod error;
mod expenses;
mod journal;

use kemxtri_kernel::{clock::Clock, uuid::Uuid};
use kemxtri_postgres::{Audit, Tx};

use crate::{FinanceError, domain};

/// Finance use cases on the caller's connection. Savepoints compose with an outer transaction.
pub struct Finance<'a, 'b> {
    tx: &'a Tx<'b>,
    clock: &'a dyn Clock,
    audit: &'a Audit,
    utc_offset_minutes: i32,
}

impl<'a, 'b> Finance<'a, 'b> {
    /// The offset is minutes east of UTC, used when assigning document numbers.
    /// Writes record `audit` as who changed them.
    pub fn new(
        tx: &'a Tx<'b>,
        clock: &'a dyn Clock,
        audit: &'a Audit,
        utc_offset_minutes: i32,
    ) -> Self {
        Self {
            tx,
            clock,
            audit,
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
        self.tx.atomically("finance_op", operation)
    }
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}
