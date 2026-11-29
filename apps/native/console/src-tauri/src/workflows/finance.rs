//! Resolve supplier records at the composition root before Finance stores a snapshot.

use kemxtri_finance::{ExpenseInput, Finance, SupplierSnapshot};
use kemxtri_kernel::{clock::SystemClock, message::Message, uuid::Uuid};
use kemxtri_partners::{PartnerKind, Partners, PartnersError};
use rusqlite::Connection;

use crate::error::CommandError;

pub fn save_expense(
    conn: &Connection,
    id: &str,
    input: ExpenseInput,
    supplier_id: Option<&str>,
) -> Result<(), CommandError> {
    let supplier = supplier_id
        .map(|supplier_id| supplier_snapshot(conn, supplier_id))
        .transpose()?;
    Ok(Finance::new(conn, &SystemClock, 0).save_expense(id, input, supplier.as_ref())?)
}

pub fn guard_supplier_delete(conn: &Connection, ids: &[String]) -> Result<(), CommandError> {
    let finance = Finance::new(conn, &SystemClock, 0);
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

fn supplier_snapshot(conn: &Connection, id: &str) -> Result<SupplierSnapshot, CommandError> {
    match Partners::new(conn, &SystemClock).get(id) {
        Ok(partner) if partner.active && partner.kind == PartnerKind::Supplier => {
            Ok(SupplierSnapshot {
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
