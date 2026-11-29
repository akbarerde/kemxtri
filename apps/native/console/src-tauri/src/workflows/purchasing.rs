//! Purchasing is the boundary between business documents and the warehouse.

use std::collections::HashSet;

use kemxtri_inventory::{Inventory, InventoryError, ItemDto};
use kemxtri_kernel::{clock::SystemClock, message::Message, uuid::Uuid};
use kemxtri_partners::{PartnerKind, Partners, PartnersError};
use kemxtri_purchasing::{
    GoodsReceiptDto, PaymentMadeDto, PaymentMadeInput, PurchaseBillDto, PurchaseItemSnapshot,
    PurchaseKind, PurchaseOrderDto, PurchaseOrderInput, Purchasing, SupplierSnapshot,
};
use rusqlite::Connection;

use super::ledger;
use crate::{error::CommandError, state::AppState};

fn write<T>(
    state: &AppState,
    work: impl FnOnce(&Connection, &Purchasing<'_>) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let result = work(&tx, &Purchasing::new(&tx, &SystemClock))?;
    tx.commit()?;
    Ok(result)
}

fn active_supplier(conn: &Connection, id: &str) -> Result<SupplierSnapshot, CommandError> {
    supplier(conn, id, true)
}

/// The supplier of an order already sent: deactivating a supplier removes it
/// from the pickers but never strands its receipts, bills or payments.
fn known_supplier(conn: &Connection, id: &str) -> Result<SupplierSnapshot, CommandError> {
    supplier(conn, id, false)
}

fn supplier(conn: &Connection, id: &str, active: bool) -> Result<SupplierSnapshot, CommandError> {
    let required = || {
        CommandError::validation(
            "supplierId",
            Message::new("error.purchasing.activeSupplier"),
        )
    };
    let partner = match Partners::new(conn, &SystemClock).get(id) {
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

fn item(inventory: &Inventory<'_>, id: &str) -> Result<ItemDto, CommandError> {
    inventory.get_item(id).map_err(|error| match error {
        InventoryError::NotFound { .. } => {
            CommandError::validation("itemId", Message::new("error.purchasing.itemRequired"))
        }
        other => other.into(),
    })
}

fn ordered_items(
    conn: &Connection,
    input: &PurchaseOrderInput,
) -> Result<Vec<PurchaseItemSnapshot>, CommandError> {
    let inventory = Inventory::new(conn, &SystemClock);
    let ids: HashSet<_> = input
        .lines
        .iter()
        .map(|line| line.item_id.as_str())
        .collect();
    ids.into_iter()
        .map(|id| {
            let item = item(&inventory, id)?;
            Ok(PurchaseItemSnapshot {
                id: item.id,
                code: item.code,
                name: item.name,
                uom: item.uom,
            })
        })
        .collect()
}

fn check_unit(inventory: &Inventory<'_>, id: &str, ordered_uom: &str) -> Result<(), CommandError> {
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
    state: &AppState,
    input: PurchaseOrderInput,
    utc_offset_minutes: i32,
) -> Result<PurchaseOrderDto, CommandError> {
    write(state, |conn, purchasing| {
        let supplier = active_supplier(conn, &input.supplier_id)?;
        let items = ordered_items(conn, &input)?;
        Ok(purchasing.create_order(input, supplier, &items, utc_offset_minutes)?)
    })
}

pub fn save_order(
    state: &AppState,
    id: &str,
    input: PurchaseOrderInput,
) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        let supplier = active_supplier(conn, &input.supplier_id)?;
        let items = ordered_items(conn, &input)?;
        Ok(purchasing.save_order(id, input, supplier, &items)?)
    })
}

pub fn send_order(state: &AppState, id: &str) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        let supplier = active_supplier(conn, &purchasing.supplier_id(PurchaseKind::Order, id)?)?;
        let inventory = Inventory::new(conn, &SystemClock);
        for line in purchasing.order_progress(id)? {
            check_unit(&inventory, &line.item.id, &line.item.uom)?;
        }
        Ok(purchasing.send_order(id, supplier)?)
    })
}

pub fn receipt_from_order(
    state: &AppState,
    id: &str,
    utc_offset_minutes: i32,
) -> Result<GoodsReceiptDto, CommandError> {
    write(state, |conn, purchasing| {
        let supplier = known_supplier(conn, &purchasing.supplier_id(PurchaseKind::Order, id)?)?;
        Ok(purchasing.receipt_from_order(id, supplier, utc_offset_minutes)?)
    })
}

pub fn receive(state: &AppState, id: &str) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        let supplier = known_supplier(conn, &purchasing.supplier_id(PurchaseKind::Receipt, id)?)?;
        let moves = purchasing.receive(id, supplier)?;
        let inventory = Inventory::new(conn, &SystemClock);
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
        ledger::receipt_received(conn, id, &moves)
    })
}

pub fn void_receipt(state: &AppState, id: &str) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        let moves = purchasing.void_receipt(id)?;
        let inventory = Inventory::new(conn, &SystemClock);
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
        ledger::receipt_voided(conn, id, &moves)
    })
}

pub fn bill_from_order(
    state: &AppState,
    id: &str,
    utc_offset_minutes: i32,
) -> Result<PurchaseBillDto, CommandError> {
    write(state, |conn, purchasing| {
        let supplier = known_supplier(conn, &purchasing.supplier_id(PurchaseKind::Order, id)?)?;
        Ok(purchasing.bill_from_order(id, supplier, utc_offset_minutes)?)
    })
}

pub fn post_bill(state: &AppState, id: &str) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        let supplier = known_supplier(conn, &purchasing.supplier_id(PurchaseKind::Bill, id)?)?;
        purchasing.post_bill(id, supplier)?;
        ledger::bill_posted(conn, id)
    })
}

pub fn void_bill(state: &AppState, id: &str) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        purchasing.void_bill(id)?;
        ledger::bill_voided(conn, id)
    })
}

pub fn record_payment(
    state: &AppState,
    bill_id: &str,
    input: PaymentMadeInput,
    account_id: &str,
    utc_offset_minutes: i32,
) -> Result<PaymentMadeDto, CommandError> {
    write(state, |conn, purchasing| {
        let supplier = known_supplier(conn, &purchasing.supplier_id(PurchaseKind::Bill, bill_id)?)?;
        let payment = purchasing.record_payment(bill_id, input, supplier, utc_offset_minutes)?;
        ledger::payment_made(conn, &payment.summary.id, account_id, utc_offset_minutes)?;
        Ok(payment)
    })
}

pub fn void_payment(state: &AppState, id: &str) -> Result<(), CommandError> {
    write(state, |conn, purchasing| {
        purchasing.void_payment(id)?;
        ledger::payment_made_voided(conn, id)
    })
}

pub fn ensure_suppliers_unused(conn: &Connection, ids: &[String]) -> Result<(), CommandError> {
    ensure_unused(ids, "error.purchasing.supplierInUse", |id| {
        Purchasing::new(conn, &SystemClock).supplier_references(id)
    })
}

pub fn ensure_items_unused(conn: &Connection, ids: &[String]) -> Result<(), CommandError> {
    ensure_unused(ids, "error.purchasing.itemInUse", |id| {
        Purchasing::new(conn, &SystemClock).item_references(id)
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
