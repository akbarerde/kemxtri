//! Resolves Sales references against Partners and Studio under the same database lock.

use std::collections::HashSet;

use kemxtri_kernel::{
    clock::{Clock, SystemClock},
    message::Message,
};
use kemxtri_partners::{PartnerDto, PartnerKind, Partners, PartnersError};
use kemxtri_projects::{Projects, ProjectsError};
use kemxtri_sales::{
    CustomerSnapshot, ProjectSnapshot, Sales, SalesDocumentDto, SalesDraftInput, SalesKind,
    SalesPaymentInput, SalesSummaryDto, WristbandSnapshot, local_date,
};
use rusqlite::Connection;

use super::ledger;
use crate::{error::CommandError, state::AppState};

pub fn today(utc_offset_minutes: i32) -> Result<String, CommandError> {
    Ok(local_date(SystemClock.now_unix_ms(), utc_offset_minutes)?)
}

fn active_customer(conn: &Connection, id: &str) -> Result<PartnerDto, CommandError> {
    customer(conn, id, true)
}

/// The customer of a document already under way: deactivating a customer
/// removes it from the pickers but never strands its deliveries, invoices
/// or payments.
fn known_customer(conn: &Connection, id: &str) -> Result<PartnerDto, CommandError> {
    customer(conn, id, false)
}

fn customer(conn: &Connection, id: &str, active: bool) -> Result<PartnerDto, CommandError> {
    let otherwise =
        || CommandError::validation("customer", Message::new("error.sales.activeCustomer"));
    match Partners::new(conn, &SystemClock).get(id) {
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

fn with_transaction<T>(
    state: &AppState,
    f: impl FnOnce(&Connection, &Sales<'_>) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let conn = state.lock_db()?;
    let tx = conn.unchecked_transaction()?;
    let value = f(&tx, &Sales::new(&tx, &SystemClock))?;
    tx.commit()?;
    Ok(value)
}

pub fn list_documents(
    state: &AppState,
    kind: SalesKind,
    utc_offset_minutes: i32,
) -> Result<Vec<SalesSummaryDto>, CommandError> {
    let conn = state.lock_db()?;
    let mut docs =
        Sales::new(&conn, &SystemClock).list_documents(kind, &today(utc_offset_minutes)?)?;
    if docs.iter().any(|doc| doc.project.is_some()) {
        let projects: HashSet<_> = Projects::new(&conn, &SystemClock)
            .list_projects()?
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
    state: &AppState,
    kind: SalesKind,
    id: &str,
    utc_offset_minutes: i32,
) -> Result<SalesDocumentDto, CommandError> {
    let conn = state.lock_db()?;
    let mut doc =
        Sales::new(&conn, &SystemClock).get_document(kind, id, &today(utc_offset_minutes)?)?;
    if let Some(project) = &doc.summary.project {
        let projects = Projects::new(&conn, &SystemClock);
        let wristbands: HashSet<_> = match projects.get_project(&project.id) {
            Ok(_) => projects
                .list_wristbands(Some(&project.id))?
                .into_iter()
                .map(|w| w.id)
                .collect(),
            Err(ProjectsError::NotFound { .. }) => {
                doc.summary.project_deleted = true;
                HashSet::new()
            }
            Err(error) => return Err(error.into()),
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
    state: &AppState,
    kind: SalesKind,
    customer_id: &str,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    with_transaction(state, |conn, sales| {
        let customer = snapshot(active_customer(conn, customer_id)?);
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
    })
}

pub fn create_from(
    state: &AppState,
    kind: SalesKind,
    source_id: &str,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    with_transaction(state, |conn, sales| {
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
            SalesKind::Order => active_customer(conn, &customer_id)?,
            _ => known_customer(conn, &customer_id)?,
        };
        let terms = customer.payment_terms_days;
        let customer = snapshot(customer);
        Ok(match kind {
            SalesKind::Order => {
                sales.order_from_quotation(source_id, customer, utc_offset_minutes)?
            }
            SalesKind::Delivery => {
                sales.delivery_from_order(source_id, customer, utc_offset_minutes)?
            }
            SalesKind::Invoice => {
                sales.invoice_from_order(source_id, customer, terms, utc_offset_minutes)?
            }
            _ => unreachable!("checked above"),
        })
    })
}

pub fn save_quotation(
    state: &AppState,
    id: &str,
    customer_id: &str,
    input: SalesDraftInput,
) -> Result<(), CommandError> {
    with_transaction(state, |conn, sales| {
        let customer = snapshot(active_customer(conn, customer_id)?);
        Ok(sales.save_quotation(id, customer, input)?)
    })
}

pub fn save_order(
    state: &AppState,
    id: &str,
    customer_id: &str,
    project_id: Option<&str>,
    input: SalesDraftInput,
) -> Result<(), CommandError> {
    with_transaction(state, |conn, sales| {
        let customer = snapshot(active_customer(conn, customer_id)?);
        let current = sales.get_document(SalesKind::Order, id, &today(0)?)?;
        let projects = Projects::new(conn, &SystemClock);
        let project = resolve_project(&projects, project_id, current.summary.project.as_ref())?;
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
                &projects,
                id,
                project.as_ref(),
                &current,
            )?);
        }
        Ok(sales.save_order(id, customer, input, project, &wristbands)?)
    })
}

fn resolve_project(
    projects: &Projects<'_>,
    project_id: Option<&str>,
    previous: Option<&ProjectSnapshot>,
) -> Result<Option<ProjectSnapshot>, CommandError> {
    let Some(id) = project_id else {
        return Ok(None);
    };
    match projects.get_project(id) {
        Ok(project) => Ok(Some(ProjectSnapshot {
            id: project.id,
            name: project.name,
        })),
        Err(ProjectsError::NotFound { .. }) if previous.is_some_and(|project| project.id == id) => {
            Ok(previous.cloned())
        }
        Err(ProjectsError::NotFound { .. }) => Err(CommandError::validation(
            "project",
            Message::new("error.sales.existingProject"),
        )),
        Err(error) => Err(error.into()),
    }
}

fn resolve_wristband(
    projects: &Projects<'_>,
    id: &str,
    project: Option<&ProjectSnapshot>,
    current: &SalesDocumentDto,
) -> Result<WristbandSnapshot, CommandError> {
    let invalid =
        || CommandError::validation("wristband", Message::new("error.sales.wristbandProject"));
    let project = project.ok_or_else(invalid)?;
    match projects.get_wristband(id) {
        Ok(wristband) if wristband.project_id == project.id => Ok(WristbandSnapshot {
            id: wristband.id,
            name: wristband.name,
        }),
        Err(ProjectsError::NotFound { .. })
            if current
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
        Ok(_) | Err(ProjectsError::NotFound { .. }) => Err(invalid()),
        Err(error) => Err(error.into()),
    }
}

pub fn finalize(state: &AppState, kind: SalesKind, id: &str) -> Result<(), CommandError> {
    with_transaction(state, |conn, sales| {
        let customer_id = sales.customer_id(kind, id)?;
        let customer = snapshot(match kind {
            SalesKind::Quotation | SalesKind::Order => active_customer(conn, &customer_id)?,
            SalesKind::Delivery | SalesKind::Invoice => known_customer(conn, &customer_id)?,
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
                ledger::invoice_issued(conn, id)?;
            }
            SalesKind::Payment => {
                return Err(CommandError::validation(
                    "kind",
                    Message::new("error.sales.invalidSource"),
                ));
            }
        }
        Ok(())
    })
}

pub fn record_payment(
    state: &AppState,
    invoice_id: &str,
    input: SalesPaymentInput,
    account_id: &str,
    utc_offset_minutes: i32,
) -> Result<String, CommandError> {
    with_transaction(state, |conn, sales| {
        let customer = snapshot(known_customer(
            conn,
            &sales.customer_id(SalesKind::Invoice, invoice_id)?,
        )?);
        let id = sales.record_payment(invoice_id, customer, input, utc_offset_minutes)?;
        ledger::payment_received(conn, &id, account_id, utc_offset_minutes)?;
        Ok(id)
    })
}

pub fn void_invoice(state: &AppState, id: &str) -> Result<(), CommandError> {
    with_transaction(state, |conn, sales| {
        sales.void_invoice(id)?;
        ledger::invoice_voided(conn, id)
    })
}

pub fn void_payment(state: &AppState, id: &str) -> Result<(), CommandError> {
    with_transaction(state, |conn, sales| {
        sales.void_payment(id)?;
        ledger::payment_received_voided(conn, id)
    })
}

/// Refuses to delete a customer that any sales document refers to.
pub fn ensure_customers_unused(conn: &Connection, ids: &[String]) -> Result<(), CommandError> {
    let sales = Sales::new(conn, &SystemClock);
    let partners = Partners::new(conn, &SystemClock);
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
