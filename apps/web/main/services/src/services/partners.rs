//! Deleting customers and suppliers: every module that refers to partners
//! guards the deletion here, in one transaction.

use kemxtri_kernel::clock::Clock;
use kemxtri_partners::Partners;

use super::{finance, purchasing, sales};
use kemxtri_postgres::{Audit, Tx, error::CommandError};

pub fn delete(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    // Lock first: the reference counts below then see every document that
    // picked these partners up (`get_for_use`) and committed meanwhile.
    Partners::new(tx, clock, audit).lock(ids)?;
    sales::ensure_customers_unused(tx, clock, audit, ids)?;
    purchasing::ensure_suppliers_unused(tx, clock, audit, ids)?;
    finance::guard_supplier_delete(tx, clock, audit, ids)?;
    Partners::new(tx, clock, audit).delete(ids)?;
    Ok(())
}
