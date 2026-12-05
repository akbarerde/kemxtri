//! sales commands.

use super::{
    Actor, SalesAcceptQuotationArgs, SalesCancelOrderArgs, SalesCreateDraftArgs,
    SalesCreateFromArgs, SalesDeleteDraftArgs, SalesFinalizeArgs, SalesGetCompanyArgs,
    SalesGetDocumentArgs, SalesListDocumentsArgs, SalesOrderProgressArgs, SalesRecordPaymentArgs,
    SalesRejectQuotationArgs, SalesSaveCompanyArgs, SalesSaveDeliveryArgs, SalesSaveInvoiceArgs,
    SalesSaveOrderArgs, SalesSaveQuotationArgs, SalesVoidDeliveryArgs, SalesVoidInvoiceArgs,
    SalesVoidPaymentArgs,
};
use crate::services::{audit, sales as service};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use kemxtri_sales::{
    Sales, SalesCompany, SalesDocumentDto, SalesOrderProgressDto, SalesSummaryDto,
};

pub(super) fn sales_list_documents(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesListDocumentsArgs,
    clock: &dyn Clock,
) -> Result<Vec<SalesSummaryDto>, CommandError> {
    let audit = audit(actor, clock)?;
    service::list_documents(tx, clock, &audit, args.kind, args.utc_offset_minutes)
}

pub(super) fn sales_get_document(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesGetDocumentArgs,
    clock: &dyn Clock,
) -> Result<SalesDocumentDto, CommandError> {
    let audit = audit(actor, clock)?;
    service::get_document(
        tx,
        clock,
        &audit,
        args.kind,
        &args.id,
        args.utc_offset_minutes,
    )
}

pub(super) fn sales_create_draft(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesCreateDraftArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    service::create_draft(
        tx,
        clock,
        &audit,
        args.kind,
        &args.customer_id,
        args.utc_offset_minutes,
    )
}

pub(super) fn sales_create_from(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesCreateFromArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    service::create_from(
        tx,
        clock,
        &audit,
        args.kind,
        &args.source_id,
        args.utc_offset_minutes,
    )
}

pub(super) fn sales_save_quotation(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesSaveQuotationArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::save_quotation(tx, clock, &audit, &args.id, &args.customer_id, args.input)
}

pub(super) fn sales_save_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesSaveOrderArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::save_order(
        tx,
        clock,
        &audit,
        &args.id,
        &args.customer_id,
        args.project_id.as_deref(),
        args.input,
    )
}

pub(super) fn sales_save_delivery(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesSaveDeliveryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).save_delivery(&args.id, args.input)?)
}

pub(super) fn sales_save_invoice(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesSaveInvoiceArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).save_invoice(&args.id, args.input)?)
}

pub(super) fn sales_delete_draft(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesDeleteDraftArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).delete_draft(args.kind, &args.id)?)
}

pub(super) fn sales_finalize(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesFinalizeArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::finalize(tx, clock, &audit, args.kind, &args.id)
}

pub(super) fn sales_order_progress(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesOrderProgressArgs,
    clock: &dyn Clock,
) -> Result<Vec<SalesOrderProgressDto>, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).order_progress(&args.id)?)
}

pub(super) fn sales_record_payment(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesRecordPaymentArgs,
    clock: &dyn Clock,
) -> Result<String, CommandError> {
    let audit = audit(actor, clock)?;
    service::record_payment(
        tx,
        clock,
        &audit,
        &args.invoice_id,
        args.input,
        &args.account_id,
        args.utc_offset_minutes,
    )
}

pub(super) fn sales_accept_quotation(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesAcceptQuotationArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).accept_quotation(&args.id)?)
}

pub(super) fn sales_reject_quotation(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesRejectQuotationArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).reject_quotation(&args.id)?)
}

pub(super) fn sales_cancel_order(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesCancelOrderArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).cancel_order(&args.id)?)
}

pub(super) fn sales_void_delivery(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesVoidDeliveryArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).void_delivery(&args.id)?)
}

pub(super) fn sales_void_invoice(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesVoidInvoiceArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::void_invoice(tx, clock, &audit, &args.id)
}

pub(super) fn sales_void_payment(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesVoidPaymentArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    service::void_payment(tx, clock, &audit, &args.id)
}

pub(super) fn sales_get_company(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    _: SalesGetCompanyArgs,
    clock: &dyn Clock,
) -> Result<SalesCompany, CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).get_company()?)
}

pub(super) fn sales_save_company(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: SalesSaveCompanyArgs,
    clock: &dyn Clock,
) -> Result<(), CommandError> {
    let audit = audit(actor, clock)?;
    Ok(Sales::new(tx, clock, &audit).save_company(args.input)?)
}
