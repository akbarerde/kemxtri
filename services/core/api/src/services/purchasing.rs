//! Purchasing is the boundary between business documents and the warehouse:
//! a receipt moves stock in the same transaction that issues it.

use std::collections::HashSet;

use super::ledger::{self, Ctx};
use kemxtri_inventory::{Inventory, InventoryError, ItemDto};
use kemxtri_kernel::{clock::Clock, message::Message, uuid::Uuid};
use kemxtri_partners::{PartnerKind, Partners, PartnersError};
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_purchasing::{
    GoodsReceiptDto, PaymentMadeDto, PaymentMadeInput, PurchaseBillDto, PurchaseItemSnapshot,
    PurchaseKind, PurchaseOrderDto, PurchaseOrderInput, Purchasing, SupplierSnapshot,
};

fn active_supplier(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<SupplierSnapshot, CommandError> {
    supplier(tx, clock, audit, id, true)
}

/// The supplier of an order already sent: deactivating a supplier removes it
/// from the pickers but never strands its receipts, bills or payments.
fn known_supplier(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<SupplierSnapshot, CommandError> {
    supplier(tx, clock, audit, id, false)
}

fn supplier(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    active: bool,
) -> Result<SupplierSnapshot, CommandError> {
    let required = || {
        CommandError::validation(
            "supplierId",
            Message::new("error.purchasing.activeSupplier"),
        )
    };
    let partner = match Partners::new(tx, clock, audit).get_for_use(id) {
        Ok(partner) if partner.kind == PartnerKind::Supplier && (partner.active || !active) => {
            partner
        }
        Ok(_) | Err(PartnersError::NotFound { .. }) => return Err(required()),
        Err(error) => return Err(error.into()),
    };
    Ok(SupplierSnapshot {
        id: partner.id,
        code: partner.code,
        name: partner.name,
        address: partner.address,
        city: partner.city,
        tax_id: partner.tax_id,
        payment_terms_days: partner.payment_terms_days,
    })
}

fn item(inventory: &Inventory<'_, '_>, id: &str) -> Result<ItemDto, CommandError> {
    item_required(inventory.get_item(id))
}

fn item_required(found: Result<ItemDto, InventoryError>) -> Result<ItemDto, CommandError> {
    found.map_err(|error| match error {
        InventoryError::NotFound { .. } => {
            CommandError::validation("itemId", Message::new("error.purchasing.itemRequired"))
        }
        other => other.into(),
    })
}

fn ordered_items(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    input: &PurchaseOrderInput,
) -> Result<Vec<PurchaseItemSnapshot>, CommandError> {
    let inventory = Inventory::new(tx, clock, audit);
    // In the order the lines name them, so the first missing item is the one reported.
    let mut seen = HashSet::new();
    input
        .lines
        .iter()
        .map(|line| line.item_id.as_str())
        .filter(|id| seen.insert(*id))
        .map(|id| {
            // Share-locked: a concurrent delete waits and then counts this order.
            let item = item_required(inventory.get_item_for_use(id))?;
            Ok(PurchaseItemSnapshot {
                id: item.id,
                code: item.code,
                name: item.name,
                uom: item.uom,
            })
        })
        .collect()
}

fn check_unit(
    inventory: &Inventory<'_, '_>,
    id: &str,
    ordered_uom: &str,
) -> Result<(), CommandError> {
    let item = item(inventory, id)?;
    if item.uom != ordered_uom {
        return Err(CommandError::conflict(
            "itemId",
            Message::new("error.purchasing.itemUnitChanged").with("name", item.name),
        ));
    }
    Ok(())
}

pub fn create_order(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    input: PurchaseOrderInput,
    utc_offset_minutes: i32,
) -> Result<PurchaseOrderDto, CommandError> {
    let supplier = active_supplier(tx, clock, audit, &input.supplier_id)?;
    let items = ordered_items(tx, clock, audit, &input)?;
    Ok(Purchasing::new(tx, clock, audit).create_order(
        input,
        supplier,
        &items,
        utc_offset_minutes,
    )?)
}

pub fn save_order(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    input: PurchaseOrderInput,
) -> Result<(), CommandError> {
    let supplier = active_supplier(tx, clock, audit, &input.supplier_id)?;
    let items = ordered_items(tx, clock, audit, &input)?;
    Ok(Purchasing::new(tx, clock, audit).save_order(id, input, supplier, &items)?)
}

pub fn send_order(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let supplier = active_supplier(
        tx,
        clock,
        audit,
        &purchasing.supplier_id(PurchaseKind::Order, id)?,
    )?;
    let inventory = Inventory::new(tx, clock, audit);
    for line in purchasing.order_progress(id)? {
        check_unit(&inventory, &line.item.id, &line.item.uom)?;
    }
    Ok(purchasing.send_order(id, supplier)?)
}

pub fn receipt_from_order(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    utc_offset_minutes: i32,
) -> Result<GoodsReceiptDto, CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let supplier = known_supplier(
        tx,
        clock,
        audit,
        &purchasing.supplier_id(PurchaseKind::Order, id)?,
    )?;
    Ok(purchasing.receipt_from_order(id, supplier, utc_offset_minutes)?)
}

pub fn receive(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let supplier = known_supplier(
        tx,
        clock,
        audit,
        &purchasing.supplier_id(PurchaseKind::Receipt, id)?,
    )?;
    let moves = purchasing.receive(id, supplier)?;
    let inventory = Inventory::new(tx, clock, audit);
    for line in &moves.lines {
        check_unit(&inventory, &line.item_id, &line.uom)?;
        inventory.receive_stock(
            &line.item_id,
            line.quantity,
            line.value_sen,
            &moves.reference,
            id,
        )?;
    }
    ledger::receipt_received(&Ctx::new(tx, clock, audit), id, &moves)
}

pub fn void_receipt(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    let moves = Purchasing::new(tx, clock, audit).void_receipt(id)?;
    let inventory = Inventory::new(tx, clock, audit);
    for line in &moves.lines {
        check_unit(&inventory, &line.item_id, &line.uom)?;
        inventory
            .return_received_stock(
                &line.item_id,
                line.quantity,
                line.value_sen,
                &moves.reference,
                id,
            )
            .map_err(|error| match error {
                InventoryError::InsufficientStock { available } => CommandError::conflict(
                    "quantity",
                    Message::new("error.purchasing.stockUsed").with("available", available),
                ),
                other => other.into(),
            })?;
    }
    ledger::receipt_voided(&Ctx::new(tx, clock, audit), id, &moves)
}

pub fn bill_from_order(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    utc_offset_minutes: i32,
) -> Result<PurchaseBillDto, CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let supplier = known_supplier(
        tx,
        clock,
        audit,
        &purchasing.supplier_id(PurchaseKind::Order, id)?,
    )?;
    Ok(purchasing.bill_from_order(id, supplier, utc_offset_minutes)?)
}

pub fn post_bill(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let supplier = known_supplier(
        tx,
        clock,
        audit,
        &purchasing.supplier_id(PurchaseKind::Bill, id)?,
    )?;
    purchasing.post_bill(id, supplier)?;
    ledger::bill_posted(&Ctx::new(tx, clock, audit), id)
}

pub fn void_bill(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    Purchasing::new(tx, clock, audit).void_bill(id)?;
    ledger::bill_voided(&Ctx::new(tx, clock, audit), id)
}

pub fn record_payment(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    bill_id: &str,
    input: PaymentMadeInput,
    account_id: &str,
    utc_offset_minutes: i32,
) -> Result<PaymentMadeDto, CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let supplier = known_supplier(
        tx,
        clock,
        audit,
        &purchasing.supplier_id(PurchaseKind::Bill, bill_id)?,
    )?;
    let payment = purchasing.record_payment(bill_id, input, supplier, utc_offset_minutes)?;
    ledger::payment_made(
        &Ctx::new(tx, clock, audit),
        &payment.summary.id,
        account_id,
        utc_offset_minutes,
    )?;
    Ok(payment)
}

pub fn void_payment(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    Purchasing::new(tx, clock, audit).void_payment(id)?;
    ledger::payment_made_voided(&Ctx::new(tx, clock, audit), id)
}

pub fn ensure_suppliers_unused(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    ensure_unused(ids, "error.purchasing.supplierInUse", |id| {
        Purchasing::new(tx, clock, audit).supplier_references(id)
    })
}

pub fn ensure_items_unused(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    ensure_unused(ids, "error.purchasing.itemInUse", |id| {
        Purchasing::new(tx, clock, audit).item_references(id)
    })
}

fn ensure_unused(
    ids: &[String],
    key: &'static str,
    references: impl Fn(&str) -> Result<u32, kemxtri_purchasing::PurchasingError>,
) -> Result<(), CommandError> {
    // Both master-data facades accept UUIDs in several forms.
    for id in ids.iter().filter_map(|id| Uuid::parse_str(id).ok()) {
        let count = references(&id.to_string())?;
        if count > 0 {
            return Err(CommandError::conflict(
                "id",
                Message::new(key).with("count", count),
            ));
        }
    }
    Ok(())
}
