//! Sales use cases and transaction boundaries.

mod fulfillment;
mod payment;
mod reports;

pub use reports::{InvoiceAmounts, InvoiceReportRow, PaymentPosting};

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, expected_version};

use super::{
    dto::*,
    error::{SalesError, invalid},
};
use crate::{
    domain::{
        Amounts, QUANTITY_MAX, SalesId, check_rate, line_amount, local_date, money, not_before,
        parse_date, rupiah, text, totals, valid_until,
    },
    infrastructure::postgres::{Header, Line, PgSales},
};

pub struct Sales<'a, 'b> {
    repo: PgSales<'a, 'b>,
    clock: &'a dyn Clock,
}

/// What saving a draft changes in its header.
struct DraftEdit {
    date: String,
    notes: String,
    tax_rate_bp: Option<u32>,
    /// The version the editor loaded; `None` skips the check.
    expected: Option<i64>,
}

struct NewDocument {
    date: String,
    customer: CustomerSnapshot,
    source_id: Option<String>,
    tax_rate_bp: Option<u32>,
    notes: String,
    valid_until: Option<String>,
    due_date: Option<String>,
    lines: Vec<Line>,
}

impl NewDocument {
    fn draft(date: String, customer: CustomerSnapshot) -> Self {
        Self {
            date,
            customer,
            source_id: None,
            tax_rate_bp: None,
            notes: String::new(),
            valid_until: None,
            due_date: None,
            lines: Vec::new(),
        }
    }
}

impl<'a, 'b> Sales<'a, 'b> {
    /// The facade over `tx`; writes record `audit` as who changed them.
    pub fn new(tx: &'a Tx<'b>, clock: &'a dyn Clock, audit: &'a Audit) -> Self {
        Self {
            repo: PgSales { tx, audit },
            clock,
        }
    }

    pub fn list_documents(
        &self,
        kind: SalesKind,
        today: &str,
    ) -> Result<Vec<SalesSummaryDto>, SalesError> {
        parse_date(today, "date")?;
        Ok(self
            .repo
            .list(kind)?
            .iter()
            .map(|doc| summary(kind, doc, today))
            .collect())
    }

    pub fn get_document(
        &self,
        kind: SalesKind,
        id: &str,
        today: &str,
    ) -> Result<SalesDocumentDto, SalesError> {
        parse_date(today, "date")?;
        let doc = self.header(kind, id)?;
        let summary = summary(kind, &doc, today);
        let progress = match kind {
            SalesKind::Order => self.order_progress(id)?,
            SalesKind::Delivery | SalesKind::Invoice => self.order_progress(source_id(&doc)?)?,
            _ => Vec::new(),
        };
        Ok(SalesDocumentDto {
            summary,
            related: self.related(kind, &doc)?,
            source_id: doc.source_id,
            valid_until: doc.valid_until,
            due_date: doc.due_date,
            tax_rate_bp: doc.tax_rate_bp,
            version: doc.version as f64,
            notes: doc.notes,
            created_at_ms: doc.created_at_ms as f64,
            updated_at_ms: doc.updated_at_ms as f64,
            subtotal: rupiah(doc.amounts.subtotal),
            tax: rupiah(doc.amounts.tax),
            paid: rupiah(doc.paid_sen),
            outstanding: if kind == SalesKind::Invoice {
                rupiah(doc.amounts.total - doc.paid_sen)
            } else {
                0.0
            },
            method: doc.method,
            reference: doc.reference,
            lines: self
                .repo
                .lines(kind, id)?
                .into_iter()
                .map(line_dto)
                .collect(),
            progress,
        })
    }

    pub fn customer_id(&self, kind: SalesKind, id: &str) -> Result<String, SalesError> {
        Ok(self.header(kind, id)?.customer.id)
    }

    pub fn create_quotation(
        &self,
        customer: CustomerSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        let date = self.today(utc_offset_minutes)?;
        let validity = valid_until(&date)?;
        let mut draft = NewDocument::draft(date, customer);
        draft.valid_until = Some(validity);
        self.create_draft(SalesKind::Quotation, draft, utc_offset_minutes)
    }

    pub fn create_order(
        &self,
        customer: CustomerSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        self.create_draft(
            SalesKind::Order,
            NewDocument::draft(self.today(utc_offset_minutes)?, customer),
            utc_offset_minutes,
        )
    }

    pub fn save_quotation(
        &self,
        id: &str,
        customer: CustomerSnapshot,
        input: SalesDraftInput,
    ) -> Result<(), SalesError> {
        self.save_main_draft(SalesKind::Quotation, id, customer, input, None, &[])
    }

    pub fn save_order(
        &self,
        id: &str,
        customer: CustomerSnapshot,
        input: SalesDraftInput,
        project: Option<ProjectSnapshot>,
        wristbands: &[WristbandSnapshot],
    ) -> Result<(), SalesError> {
        self.save_main_draft(SalesKind::Order, id, customer, input, project, wristbands)
    }

    fn save_main_draft(
        &self,
        kind: SalesKind,
        id: &str,
        customer: CustomerSnapshot,
        input: SalesDraftInput,
        project: Option<ProjectSnapshot>,
        wristbands: &[WristbandSnapshot],
    ) -> Result<(), SalesError> {
        parse_date(&input.date, "date")?;
        let validity = if kind == SalesKind::Quotation {
            let value = match input.valid_until {
                Some(value) => value,
                None => valid_until(&input.date)?,
            };
            parse_date(&value, "validUntil")?;
            not_before(&value, &input.date, "validUntil")?;
            Some(value)
        } else {
            None
        };
        let lines = input
            .lines
            .into_iter()
            .map(|line| {
                let wristband = line
                    .wristband_id
                    .as_ref()
                    .map(|id| {
                        if kind != SalesKind::Order || project.is_none() {
                            return Err(invalid("wristband", "error.sales.wristbandProject"));
                        }
                        wristbands
                            .iter()
                            .find(|w| w.id == *id)
                            .cloned()
                            .ok_or_else(|| invalid("wristband", "error.sales.wristbandProject"))
                    })
                    .transpose()?;
                let description = text(
                    &line.description,
                    "description",
                    "error.label.description",
                    1,
                    160,
                )?;
                if !(1..=QUANTITY_MAX).contains(&line.quantity) {
                    return Err(invalid("quantity", "error.sales.quantity"));
                }
                let price_sen = money(line.price, "price")?;
                check_rate(line.discount_bp, "discountBp")?;
                Ok(Line {
                    id: SalesId::new().to_string(),
                    description,
                    quantity: line.quantity,
                    price_sen,
                    discount_bp: line.discount_bp,
                    amount_sen: line_amount(line.quantity, price_sen, line.discount_bp),
                    wristband,
                    order_line_id: None,
                })
            })
            .collect::<Result<Vec<_>, SalesError>>()?;

        let expected = expected_version(input.expected_version);
        self.repo.atomically(|| {
            let mut doc = self.header_locked(kind, id)?;
            expect(&doc, SalesStatus::Draft)?;
            if doc.source_id.is_some() && customer.id != doc.customer.id {
                return Err(invalid("customer", "error.sales.sourceCustomer"));
            }
            doc.customer = customer;
            doc.project = project;
            doc.valid_until = validity;
            self.save_draft(
                kind,
                doc,
                DraftEdit {
                    date: input.date,
                    notes: input.notes,
                    tax_rate_bp: input.tax_rate_bp,
                    expected,
                },
                &lines,
            )
        })
    }

    pub fn delete_draft(&self, kind: SalesKind, id: &str) -> Result<(), SalesError> {
        self.repo.atomically(|| {
            expect(&self.header_locked(kind, id)?, SalesStatus::Draft)?;
            Ok(self.repo.delete_draft(kind, id)?)
        })
    }

    pub fn send_quotation(&self, id: &str, customer: CustomerSnapshot) -> Result<(), SalesError> {
        self.finalize(SalesKind::Quotation, id, SalesStatus::Sent, customer)
    }

    pub fn accept_quotation(&self, id: &str) -> Result<(), SalesError> {
        self.transition(
            SalesKind::Quotation,
            id,
            SalesStatus::Sent,
            SalesStatus::Accepted,
        )
    }

    pub fn reject_quotation(&self, id: &str) -> Result<(), SalesError> {
        self.transition(
            SalesKind::Quotation,
            id,
            SalesStatus::Sent,
            SalesStatus::Rejected,
        )
    }

    pub fn order_from_quotation(
        &self,
        id: &str,
        customer: CustomerSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        self.repo.atomically(|| {
            let quote = self.header_locked(SalesKind::Quotation, id)?;
            expect(&quote, SalesStatus::Accepted)?;
            same_customer(&quote, &customer)?;
            if !self.repo.children(SalesKind::Order, id)?.is_empty() {
                return Err(SalesError::AlreadyOrdered);
            }
            let mut lines = self.repo.lines(SalesKind::Quotation, id)?;
            for line in &mut lines {
                line.id = SalesId::new().to_string();
            }
            let draft = NewDocument {
                source_id: Some(id.to_owned()),
                tax_rate_bp: quote.tax_rate_bp,
                lines,
                ..NewDocument::draft(self.today(utc_offset_minutes)?, customer)
            };
            self.create_draft(SalesKind::Order, draft, utc_offset_minutes)
        })
    }

    pub fn confirm_order(&self, id: &str, customer: CustomerSnapshot) -> Result<(), SalesError> {
        self.finalize(SalesKind::Order, id, SalesStatus::Confirmed, customer)
    }

    pub fn customer_references(&self, customer_id: &str) -> Result<u32, SalesError> {
        Ok(self.repo.customer_references(customer_id)?)
    }

    pub fn get_company(&self) -> Result<SalesCompany, SalesError> {
        Ok(self.repo.get_company()?)
    }

    pub fn save_company(&self, input: SalesCompany) -> Result<(), SalesError> {
        let company = SalesCompany {
            name: text(&input.name, "name", "error.label.name", 0, 80)?,
            address: text(&input.address, "address", "error.label.address", 0, 240)?,
            phone: text(&input.phone, "phone", "error.label.phone", 0, 30)?,
            email: text(&input.email, "email", "error.label.email", 0, 120)?,
            tax_id: text(&input.tax_id, "taxId", "error.label.taxId", 0, 30)?,
            bank_details: text(
                &input.bank_details,
                "bankDetails",
                "error.label.bankDetails",
                0,
                500,
            )?,
            invoice_footer: text(
                &input.invoice_footer,
                "invoiceFooter",
                "error.label.invoiceFooter",
                0,
                500,
            )?,
        };
        Ok(self.repo.save_company(&company)?)
    }

    fn header(&self, kind: SalesKind, id: &str) -> Result<Header, SalesError> {
        self.repo.find(kind, id)?.ok_or(SalesError::NotFound)
    }

    /// The document with its row locked, for a change that reads it first.
    fn header_locked(&self, kind: SalesKind, id: &str) -> Result<Header, SalesError> {
        self.repo.find_locked(kind, id)?.ok_or(SalesError::NotFound)
    }

    fn today(&self, utc_offset_minutes: i32) -> Result<String, SalesError> {
        local_date(self.clock.now_unix_ms(), utc_offset_minutes)
    }

    fn draft_header(&self, draft: NewDocument, now: i64) -> Header {
        Header {
            id: SalesId::new().to_string(),
            number: String::new(),
            status: SalesStatus::Draft,
            date: draft.date,
            customer: draft.customer,
            tax_rate_bp: draft.tax_rate_bp,
            notes: draft.notes,
            created_at_ms: now,
            updated_at_ms: now,
            source_id: draft.source_id,
            project: None,
            valid_until: draft.valid_until,
            due_date: draft.due_date,
            amounts: Amounts::default(),
            paid_sen: 0,
            method: None,
            reference: String::new(),
            version: 1,
        }
    }

    fn create_draft(
        &self,
        kind: SalesKind,
        mut draft: NewDocument,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        let amounts = totals(draft.lines.iter().map(|l| l.amount_sen), draft.tax_rate_bp)?;
        let lines = std::mem::take(&mut draft.lines);
        let mut doc = self.draft_header(draft, self.clock.now_unix_ms());
        doc.amounts = amounts;
        self.insert(kind, doc, &lines, utc_offset_minutes)
    }

    fn insert(
        &self,
        kind: SalesKind,
        mut doc: Header,
        lines: &[Line],
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        let today = local_date(doc.created_at_ms, utc_offset_minutes)?;
        let (year, _, _) = parse_date(&today, "date")?;
        self.repo.atomically(|| {
            doc.number = self.repo.assign_number(kind, year)?;
            self.repo.insert(kind, &doc)?;
            self.repo.replace_lines(kind, &doc.id, lines)?;
            Ok(doc.id)
        })
    }

    fn save_draft(
        &self,
        kind: SalesKind,
        mut doc: Header,
        edit: DraftEdit,
        lines: &[Line],
    ) -> Result<(), SalesError> {
        let DraftEdit {
            date,
            notes,
            tax_rate_bp,
            expected,
        } = edit;
        parse_date(&date, "date")?;
        if let Some(rate) = tax_rate_bp {
            check_rate(rate, "taxRateBp")?;
        }
        doc.date = date;
        doc.tax_rate_bp = tax_rate_bp;
        doc.notes = text(&notes, "notes", "error.label.notes", 0, 500)?;
        doc.updated_at_ms = self.clock.now_unix_ms();
        doc.amounts = totals(lines.iter().map(|l| l.amount_sen), tax_rate_bp)?;
        if !self.repo.save_draft(kind, &doc, expected)? {
            return Err(SalesError::VersionConflict);
        }
        Ok(self.repo.replace_lines(kind, &doc.id, lines)?)
    }

    fn finalize(
        &self,
        kind: SalesKind,
        id: &str,
        next: SalesStatus,
        customer: CustomerSnapshot,
    ) -> Result<(), SalesError> {
        self.repo.atomically(|| {
            let mut doc = self.header_locked(kind, id)?;
            expect(&doc, SalesStatus::Draft)?;
            same_customer(&doc, &customer)?;
            require_lines(&self.repo.lines(kind, id)?)?;
            doc.customer = customer;
            self.status(kind, &doc, next)
        })
    }

    fn transition(
        &self,
        kind: SalesKind,
        id: &str,
        current: SalesStatus,
        next: SalesStatus,
    ) -> Result<(), SalesError> {
        self.repo.atomically(|| {
            let doc = self.header_locked(kind, id)?;
            expect(&doc, current)?;
            self.status(kind, &doc, next)
        })
    }

    fn status(&self, kind: SalesKind, doc: &Header, status: SalesStatus) -> Result<(), SalesError> {
        Ok(self
            .repo
            .set_status(kind, doc, status, self.clock.now_unix_ms())?)
    }

    fn related(&self, kind: SalesKind, doc: &Header) -> Result<Vec<SalesLinkDto>, SalesError> {
        let (parent, children): (_, &[SalesKind]) = match kind {
            SalesKind::Quotation => (None, &[SalesKind::Order]),
            SalesKind::Order => (
                Some(SalesKind::Quotation),
                &[SalesKind::Delivery, SalesKind::Invoice],
            ),
            SalesKind::Delivery => (Some(SalesKind::Order), &[]),
            SalesKind::Invoice => (Some(SalesKind::Order), &[SalesKind::Payment]),
            SalesKind::Payment => (Some(SalesKind::Invoice), &[]),
        };
        let mut related = Vec::new();
        if let (Some(kind), Some(id)) = (parent, &doc.source_id) {
            related.extend(self.repo.link(kind, id)?);
        }
        for &kind in children {
            related.extend(self.repo.children(kind, &doc.id)?);
        }
        Ok(related)
    }
}

fn expect(doc: &Header, status: SalesStatus) -> Result<(), SalesError> {
    if doc.status != status {
        return Err(SalesError::WrongStatus {
            number: doc.number.clone(),
            status: doc.status,
        });
    }
    Ok(())
}

fn same_customer(doc: &Header, customer: &CustomerSnapshot) -> Result<(), SalesError> {
    if customer.id != doc.customer.id {
        return Err(invalid("customer", "error.sales.sourceCustomer"));
    }
    Ok(())
}

fn require_lines(lines: &[Line]) -> Result<(), SalesError> {
    if lines.is_empty() {
        return Err(invalid("lines", "error.sales.linesRequired"));
    }
    Ok(())
}

fn source_id(doc: &Header) -> Result<&str, SalesError> {
    doc.source_id.as_deref().ok_or(SalesError::NotFound)
}

fn summary(kind: SalesKind, doc: &Header, today: &str) -> SalesSummaryDto {
    use InvoicePaymentStatus as Payment;
    let payment_status = if doc.status == SalesStatus::Issued {
        Some(if doc.paid_sen == doc.amounts.total {
            Payment::Paid
        } else if doc.due_date.as_deref().is_some_and(|due| today > due) {
            Payment::Overdue
        } else if doc.paid_sen > 0 {
            Payment::PartlyPaid
        } else {
            Payment::Unpaid
        })
    } else {
        None
    };
    SalesSummaryDto {
        id: doc.id.clone(),
        kind,
        number: doc.number.clone(),
        status: doc.status,
        date: doc.date.clone(),
        customer: doc.customer.clone(),
        project: doc.project.clone(),
        project_deleted: false,
        total: rupiah(doc.amounts.total),
        payment_status,
    }
}

fn line_dto(l: Line) -> SalesLineDto {
    SalesLineDto {
        id: l.id,
        description: l.description,
        quantity: l.quantity,
        price: rupiah(l.price_sen),
        discount_bp: l.discount_bp,
        amount: rupiah(l.amount_sen),
        wristband: l.wristband,
        wristband_deleted: false,
        order_line_id: l.order_line_id,
    }
}
