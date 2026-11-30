//! Resolves Sales references against Partners and the studio directory, in
//! the caller's transaction.

use std::collections::HashSet;

use kemxtri_kernel::{clock::Clock, message::Message};
use kemxtri_partners::{PartnerDto, PartnerKind, Partners, PartnersError};
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_sales::{
    CustomerSnapshot, ProjectSnapshot, Sales, SalesDocumentDto, SalesDraftInput, SalesKind,
    SalesPaymentInput, SalesSummaryDto, WristbandSnapshot, local_date,
};
use kemxtri_studio_directory::StudioDirectory;

use super::ledger::{self, Ctx};

pub fn today(clock: &dyn Clock, utc_offset_minutes: i32) -> Result<String, CommandError> {
    Ok(local_date(clock.now_unix_ms(), utc_offset_minutes)?)
}

fn active_customer(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<PartnerDto, CommandError> {
    customer(tx, clock, audit, id, true)
}

/// The customer of a document already under way: deactivating a customer
/// removes it from the pickers but never strands its deliveries, invoices
/// or payments.
fn known_customer(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<PartnerDto, CommandError> {
    customer(tx, clock, audit, id, false)
}

fn customer(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    active: bool,
) -> Result<PartnerDto, CommandError> {
    let otherwise =
        || CommandError::validation("customer", Message::new("error.sales.activeCustomer"));
    match Partners::new(tx, clock, audit).get_for_use(id) {
        Ok(customer) if customer.kind == PartnerKind::Customer && (customer.active || !active) => {
            Ok(customer)
        }
        Ok(_) | Err(PartnersError::NotFound { .. }) => Err(otherwise()),
        Err(error) => Err(error.into()),
    }
}

fn snapshot(customer: PartnerDto) -> CustomerSnapshot {
    CustomerSnapshot {
        id: customer.id,
        code: customer.code,
        name: customer.name,
        address: customer.address,
        city: customer.city,
        tax_id: customer.tax_id,
    }
}

pub fn list_documents(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    kind: SalesKind,
    utc_offset_minutes: i32,
) -> Result<Vec<SalesSummaryDto>, CommandError> {
    let mut docs =
        Sales::new(tx, clock, audit).list_documents(kind, &today(clock, utc_offset_minutes)?)?;
    if docs.iter().any(|doc| doc.project.is_some()) {
        let projects: HashSet<_> = StudioDirectory::new(tx, audit)
            .projects()?
            .into_iter()
            .map(|project| project.id)
            .collect();
        for doc in &mut docs {
            doc.project_deleted = doc
                .project
                .as_ref()
                .is_some_and(|project| !projects.contains(&project.id));
        }
    }
    Ok(docs)
}

pub fn get_document(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    kind: SalesKind,
    id: &str,
    utc_offset_minutes: i32,
) -> Result<SalesDocumentDto, CommandError> {
    let mut doc =
        Sales::new(tx, clock, audit).get_document(kind, id, &today(clock, utc_offset_minutes)?)?;
    if let Some(project) = &doc.summary.project {
        let directory = StudioDirectory::new(tx, audit);
        let wristbands: HashSet<_> = if directory.project(&project.id)?.is_some() {
            directory
                .wristbands()?
                .into_iter()
                .filter(|w| w.project_id == project.id)
                .map(|w| w.id)
                .collect()
        } else {
            doc.summary.project_deleted = true;
            HashSet::new()
        };
        for line in doc
            .lines
            .iter_mut()
            .chain(doc.progress.iter_mut().map(|row| &mut row.line))
        {
            line.wristband_deleted = line
                .wristband
                .as_ref()
                .is_some_and(|w| !wristbands.contains(&w.id));
        }
    }
    Ok(doc)
}

pub fn create_draft(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    kind: SalesKind,
    customer_id: &str,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let customer = snapshot(active_customer(tx, clock, audit, customer_id)?);
    Ok(match kind {
        SalesKind::Quotation => sales.create_quotation(customer, utc_offset_minutes)?,
        SalesKind::Order => sales.create_order(customer, utc_offset_minutes)?,
        _ => {
            return Err(CommandError::validation(
                "kind",
                Message::new("error.sales.sourceRequired"),
            ));
        }
    })
}

pub fn create_from(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    kind: SalesKind,
    source_id: &str,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let source_kind = match kind {
        SalesKind::Order => SalesKind::Quotation,
        SalesKind::Delivery | SalesKind::Invoice => SalesKind::Order,
        _ => {
            return Err(CommandError::validation(
                "kind",
                Message::new("error.sales.invalidSource"),
            ));
        }
    };
    let customer_id = sales.customer_id(source_kind, source_id)?;
    let customer = match kind {
        SalesKind::Order => active_customer(tx, clock, audit, &customer_id)?,
        _ => known_customer(tx, clock, audit, &customer_id)?,
    };
    let terms = customer.payment_terms_days;
    let customer = snapshot(customer);
    Ok(match kind {
        SalesKind::Order => sales.order_from_quotation(source_id, customer, utc_offset_minutes)?,
        SalesKind::Delivery => {
            sales.delivery_from_order(source_id, customer, utc_offset_minutes)?
        }
        SalesKind::Invoice => {
            sales.invoice_from_order(source_id, customer, terms, utc_offset_minutes)?
        }
        _ => unreachable!("checked above"),
    })
}

pub fn save_quotation(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    customer_id: &str,
    input: SalesDraftInput,
) -> Result<(), CommandError> {
    let customer = snapshot(active_customer(tx, clock, audit, customer_id)?);
    Ok(Sales::new(tx, clock, audit).save_quotation(id, customer, input)?)
}

pub fn save_order(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
    customer_id: &str,
    project_id: Option<&str>,
    input: SalesDraftInput,
) -> Result<(), CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let customer = snapshot(active_customer(tx, clock, audit, customer_id)?);
    let current = sales.get_document(SalesKind::Order, id, &today(clock, 0)?)?;
    let directory = StudioDirectory::new(tx, audit);
    let project = resolve_project(&directory, project_id, current.summary.project.as_ref())?;
    let mut wristbands = Vec::new();
    let mut seen = HashSet::new();
    for id in input
        .lines
        .iter()
        .filter_map(|line| line.wristband_id.as_deref())
    {
        if !seen.insert(id) {
            continue;
        }
        wristbands.push(resolve_wristband(
            &directory,
            id,
            project.as_ref(),
            &current,
        )?);
    }
    Ok(sales.save_order(id, customer, input, project, &wristbands)?)
}

/// The project a Sales Order may link: one in the studio directory, or the
/// one this draft already carries (its snapshot outlives the project).
fn resolve_project(
    directory: &StudioDirectory<'_, '_>,
    project_id: Option<&str>,
    previous: Option<&ProjectSnapshot>,
) -> Result<Option<ProjectSnapshot>, CommandError> {
    let Some(id) = project_id else {
        return Ok(None);
    };
    match directory.project(id)? {
        Some(project) => Ok(Some(ProjectSnapshot {
            id: project.id,
            name: project.name,
        })),
        None if previous.is_some_and(|project| project.id == id) => Ok(previous.cloned()),
        None => Err(CommandError::validation(
            "project",
            Message::new("error.sales.existingProject"),
        )),
    }
}

fn resolve_wristband(
    directory: &StudioDirectory<'_, '_>,
    id: &str,
    project: Option<&ProjectSnapshot>,
    current: &SalesDocumentDto,
) -> Result<WristbandSnapshot, CommandError> {
    let invalid =
        || CommandError::validation("wristband", Message::new("error.sales.wristbandProject"));
    let project = project.ok_or_else(invalid)?;
    match directory.wristband(id)? {
        Some(wristband) if wristband.project_id == project.id => Ok(WristbandSnapshot {
            id: wristband.id,
            name: wristband.name,
        }),
        None if current
            .summary
            .project
            .as_ref()
            .is_some_and(|previous| previous.id == project.id) =>
        {
            // Preserve the snapshot of a reference already saved on this draft.
            current
                .lines
                .iter()
                .filter_map(|line| line.wristband.as_ref())
                .find(|wristband| wristband.id == id)
                .cloned()
                .ok_or_else(invalid)
        }
        Some(_) | None => Err(invalid()),
    }
}

pub fn finalize(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    kind: SalesKind,
    id: &str,
) -> Result<(), CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let customer_id = sales.customer_id(kind, id)?;
    let customer = snapshot(match kind {
        SalesKind::Quotation | SalesKind::Order => active_customer(tx, clock, audit, &customer_id)?,
        SalesKind::Delivery | SalesKind::Invoice => known_customer(tx, clock, audit, &customer_id)?,
        SalesKind::Payment => {
            return Err(CommandError::validation(
                "kind",
                Message::new("error.sales.invalidSource"),
            ));
        }
    });
    match kind {
        SalesKind::Quotation => sales.send_quotation(id, customer)?,
        SalesKind::Order => sales.confirm_order(id, customer)?,
        SalesKind::Delivery => sales.deliver(id, customer)?,
        SalesKind::Invoice => {
            sales.issue_invoice(id, customer)?;
            ledger::invoice_issued(&Ctx::new(tx, clock, audit), id)?;
        }
        SalesKind::Payment => unreachable!("rejected above"),
    }
    Ok(())
}

pub fn record_payment(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    invoice_id: &str,
    input: SalesPaymentInput,
    account_id: &str,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let customer = snapshot(known_customer(
        tx,
        clock,
        audit,
        &sales.customer_id(SalesKind::Invoice, invoice_id)?,
    )?);
    let id = sales.record_payment(invoice_id, customer, input, utc_offset_minutes)?;
    ledger::payment_received(
        &Ctx::new(tx, clock, audit),
        &id,
        account_id,
        utc_offset_minutes,
    )?;
    Ok(id)
}

pub fn void_invoice(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    Sales::new(tx, clock, audit).void_invoice(id)?;
    ledger::invoice_voided(&Ctx::new(tx, clock, audit), id)
}

pub fn void_payment(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    id: &str,
) -> Result<(), CommandError> {
    Sales::new(tx, clock, audit).void_payment(id)?;
    ledger::payment_received_voided(&Ctx::new(tx, clock, audit), id)
}

/// Refuses to delete a customer that any sales document refers to.
pub fn ensure_customers_unused(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    ids: &[String],
) -> Result<(), CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let partners = Partners::new(tx, clock, audit);
    for id in ids {
        let partner = match partners.get(id) {
            Ok(partner) => partner,
            Err(PartnersError::NotFound { .. }) => continue,
            Err(error) => return Err(error.into()),
        };
        if partner.kind == PartnerKind::Customer {
            let count = sales.customer_references(&partner.id)?;
            if count > 0 {
                return Err(CommandError::conflict(
                    "customer",
                    Message::new("error.sales.customerInUse")
                        .with("name", partner.name.as_str())
                        .with("count", count),
                ));
            }
        }
    }
    Ok(())
}
