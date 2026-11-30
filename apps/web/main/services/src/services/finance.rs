//! Resolve supplier records at the composition root before Finance stores a snapshot.

use kemxtri_finance::{ExpenseInput, ExpenseSupplier, Finance};
use kemxtri_kernel::{clock::Clock, message::Message, uuid::Uuid};
use kemxtri_partners::{PartnerKind, Partners, PartnersError};
use kemxtri_postgres::{Audit, Tx, error::CommandError};

pub fn save_expense(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    input: ExpenseInput,
    supplier_id: Option<&str>,
) -> Result<(), CommandError> {
    let supplier = supplier_id
        .map(|supplier_id| supplier_snapshot(tx, clock, audit, supplier_id))
        .transpose()?;
    Ok(Finance::new(tx, clock, audit, 0).save_expense(id, input, supplier.as_ref())?)
}

pub fn guard_supplier_delete(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    let finance = Finance::new(tx, clock, audit, 0);
    for id in ids.iter().filter_map(|id| Uuid::parse_str(id).ok()) {
        let count = finance.supplier_references(&id.to_string())?;
        if count > 0 {
            return Err(CommandError::conflict(
                "supplierId",
                Message::new("error.finance.supplierInUse").with("count", count),
            ));
        }
    }
    Ok(())
}

fn supplier_snapshot(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<ExpenseSupplier, CommandError> {
    match Partners::new(tx, clock, audit).get_for_use(id) {
        Ok(partner) if partner.active && partner.kind == PartnerKind::Supplier => {
            Ok(ExpenseSupplier {
                id: partner.id,
                code: partner.code,
                name: partner.name,
            })
        }
        Ok(_) | Err(PartnersError::NotFound { .. }) => Err(CommandError::validation(
            "supplierId",
            Message::new("error.finance.supplierRequired"),
        )),
        Err(error) => Err(error.into()),
    }
}
