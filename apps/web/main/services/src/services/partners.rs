//! Deleting customers and suppliers: every module that refers to partners
//! guards the deletion here, in one transaction.

use kemxtri_kernel::clock::Clock;
use kemxtri_partners::Partners;
use kemxtri_postgres::{Audit, Tx, error::CommandError};

pub fn delete(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    Partners::new(tx, clock, audit).delete(ids)?;
    Ok(())
}
