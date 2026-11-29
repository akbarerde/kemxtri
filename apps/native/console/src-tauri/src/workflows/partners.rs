//! Deleting customers and suppliers: every module that refers to partners
//! guards the deletion here, in one transaction.

use kemxtri_kernel::clock::SystemClock;
use kemxtri_partners::Partners;

use super::{finance, purchasing, sales};
use crate::{error::CommandError, state::AppState};

pub fn delete(state: &AppState, ids: &[String]) -> Result<(), CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    sales::ensure_customers_unused(&tx, ids)?;
    purchasing::ensure_suppliers_unused(&tx, ids)?;
    finance::guard_supplier_delete(&tx, ids)?;
    Partners::new(&tx, &SystemClock).delete(ids)?;
    tx.commit()?;
    Ok(())
}
