//! Deleting customers and suppliers: every module that refers to partners
//! guards the deletion here, in one transaction.

use kemxtri_kernel::clock::Clock;
use kemxtri_partners::Partners;

use super::sales;
use kemxtri_postgres::{Audit, Tx, error::CommandError};

pub fn delete(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    sales::ensure_customers_unused(tx, clock, audit, ids)?;
    Partners::new(tx, clock, audit).delete(ids)?;
    Ok(())
}
