//! purchasing commands.

use super::{
    Actor, CancelPurchaseOrderArgs, CreateGoodsReceiptArgs, CreatePurchaseBillArgs,
    CreatePurchaseOrderArgs, DeletePurchasingDraftArgs, GetGoodsReceiptArgs, GetPaymentMadeArgs,
    GetPurchaseBillArgs, GetPurchaseOrderArgs, ListPurchasingDocumentsArgs, PostPurchaseBillArgs,
    ReceiveGoodsReceiptArgs, RecordPaymentMadeArgs, RelatedPurchasingDocumentsArgs,
    SaveGoodsReceiptArgs, SavePurchaseBillArgs, SavePurchaseOrderArgs, SendPurchaseOrderArgs,
    VoidGoodsReceiptArgs, VoidPaymentMadeArgs, VoidPurchaseBillArgs,
};
use crate::services::{audit, purchasing as service};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use kemxtri_purchasing::{
    GoodsReceiptDto, PaymentMadeDto, PurchaseBillDto, PurchaseOrderDto, PurchaseSummaryDto,
    Purchasing,
};

pub(super) fn list_purchasing_documents(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ListPurchasingDocumentsArgs,
    clock: &dyn Clock,
) -> Result<Vec<PurchaseSummaryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    let p = Purchasing::new(tx, clock, &audit);
    Ok(p.list_documents(args.kind, &p.local_date(args.utc_offset_minutes)?)?)
}

pub(super) fn related_purchasing_documents(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: RelatedPurchasingDocumentsArgs,
    clock: &dyn Clock,
) -> Result<Vec<PurchaseSummaryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    let p = Purchasing::new(tx, clock, &audit);
    Ok(p.related_documents(args.kind, &args.id, &p.local_date(args.utc_offset_minutes)?)?)
}

pub(super) fn delete_purchasing_draft(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: DeletePurchasingDraftArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).delete_draft(args.kind, &args.id)?)
}

pub(super) fn get_purchase_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetPurchaseOrderArgs,
    clock: &dyn Clock,
) -> Result<PurchaseOrderDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).get_order(&args.id)?)
}

pub(super) fn create_purchase_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreatePurchaseOrderArgs,
    clock: &dyn Clock,
) -> Result<PurchaseOrderDto, CommandError> {
    let audit = audit(actor, clock)?;
    service::create_order(tx, clock, &audit, args.input, args.utc_offset_minutes)
}

pub(super) fn save_purchase_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SavePurchaseOrderArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::save_order(tx, clock, &audit, &args.id, args.input)
}

pub(super) fn send_purchase_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SendPurchaseOrderArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::send_order(tx, clock, &audit, &args.id)
}

pub(super) fn cancel_purchase_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CancelPurchaseOrderArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).cancel_order(&args.id)?)
}

pub(super) fn get_goods_receipt(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetGoodsReceiptArgs,
    clock: &dyn Clock,
) -> Result<GoodsReceiptDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).get_receipt(&args.id)?)
}

pub(super) fn create_goods_receipt(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreateGoodsReceiptArgs,
    clock: &dyn Clock,
) -> Result<GoodsReceiptDto, CommandError> {
    let audit = audit(actor, clock)?;
    service::receipt_from_order(tx, clock, &audit, &args.order_id, args.utc_offset_minutes)
}

pub(super) fn save_goods_receipt(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SaveGoodsReceiptArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).save_receipt(&args.id, args.input)?)
}

pub(super) fn receive_goods_receipt(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: ReceiveGoodsReceiptArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::receive(tx, clock, &audit, &args.id)
}

pub(super) fn void_goods_receipt(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: VoidGoodsReceiptArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::void_receipt(tx, clock, &audit, &args.id)
}

pub(super) fn get_purchase_bill(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetPurchaseBillArgs,
    clock: &dyn Clock,
) -> Result<PurchaseBillDto, CommandError> {
    let audit = audit(actor, clock)?;
    let p = Purchasing::new(tx, clock, &audit);
    Ok(p.get_bill(&args.id, &p.local_date(args.utc_offset_minutes)?)?)
}

pub(super) fn create_purchase_bill(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: CreatePurchaseBillArgs,
    clock: &dyn Clock,
) -> Result<PurchaseBillDto, CommandError> {
    let audit = audit(actor, clock)?;
    service::bill_from_order(tx, clock, &audit, &args.order_id, args.utc_offset_minutes)
}

pub(super) fn save_purchase_bill(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SavePurchaseBillArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).save_bill(&args.id, args.input)?)
}

pub(super) fn post_purchase_bill(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: PostPurchaseBillArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::post_bill(tx, clock, &audit, &args.id)
}

pub(super) fn void_purchase_bill(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: VoidPurchaseBillArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::void_bill(tx, clock, &audit, &args.id)
}

pub(super) fn get_payment_made(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: GetPaymentMadeArgs,
    clock: &dyn Clock,
) -> Result<PaymentMadeDto, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Purchasing::new(tx, clock, &audit).get_payment(&args.id)?)
}

pub(super) fn record_payment_made(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: RecordPaymentMadeArgs,
    clock: &dyn Clock,
) -> Result<PaymentMadeDto, CommandError> {
    let audit = audit(actor, clock)?;
    service::record_payment(
        tx,
        clock,
        &audit,
        &args.bill_id,
        args.input,
        &args.account_id,
        args.utc_offset_minutes,
    )
}

pub(super) fn void_payment_made(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: VoidPaymentMadeArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::void_payment(tx, clock, &audit, &args.id)
}
