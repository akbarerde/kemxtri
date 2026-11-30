//! Fulfillment drafts, quantity limits, and order closure.

use std::collections::{HashMap, HashSet};

use kemxtri_postgres::expected_version;

use super::{
    DraftEdit, NewDocument, Sales, expect, invalid, line_dto, require_lines, same_customer,
    source_id,
};
use crate::{
    CustomerSnapshot, OrderQuantityInput, SalesChildDraftInput, SalesError, SalesKind,
    SalesOrderProgressDto, SalesStatus,
    domain::{SalesId, due_date, line_amount, not_before, parse_date},
    infrastructure::postgres::Line,
};

impl Sales<'_, '_> {
    pub fn order_progress(&self, id: &str) -> Result<Vec<SalesOrderProgressDto>, SalesError> {
        self.header(SalesKind::Order, id)?;
        Ok(self
            .repo
            .order_progress(id)?
            .into_iter()
            .map(|(line, delivered, invoiced)| SalesOrderProgressDto {
                line: line_dto(line),
                delivered,
                invoiced,
            })
            .collect())
    }

    pub fn cancel_order(&self, id: &str) -> Result<(), SalesError> {
        self.repo.atomically(|| {
            let order = self.header_locked(SalesKind::Order, id)?;
            expect(&order, SalesStatus::Confirmed)?;
            if self
                .repo
                .order_progress(id)?
                .iter()
                .any(|(_, delivered, invoiced)| *delivered > 0 || *invoiced > 0)
            {
                return Err(invalid("order", "error.sales.orderHasProgress"));
            }
            // Drafts made from the order could never be finalized once it is
            // cancelled; drop them (their numbers stay reserved, as on delete).
            for kind in [SalesKind::Delivery, SalesKind::Invoice] {
                for child in self.repo.children(kind, id)? {
                    if child.status == SalesStatus::Draft {
                        self.repo.delete_draft(kind, &child.id)?;
                    }
                }
            }
            self.status(SalesKind::Order, &order, SalesStatus::Cancelled)
        })
    }

    pub fn delivery_from_order(
        &self,
        order_id: &str,
        customer: CustomerSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        self.child_from_order(
            SalesKind::Delivery,
            order_id,
            customer,
            0,
            utc_offset_minutes,
        )
    }

    pub fn invoice_from_order(
        &self,
        order_id: &str,
        customer: CustomerSnapshot,
        terms: u32,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        self.child_from_order(
            SalesKind::Invoice,
            order_id,
            customer,
            terms,
            utc_offset_minutes,
        )
    }

    pub fn save_delivery(&self, id: &str, input: SalesChildDraftInput) -> Result<(), SalesError> {
        self.save_child(SalesKind::Delivery, id, input)
    }

    pub fn save_invoice(&self, id: &str, input: SalesChildDraftInput) -> Result<(), SalesError> {
        self.save_child(SalesKind::Invoice, id, input)
    }

    pub fn deliver(&self, id: &str, customer: CustomerSnapshot) -> Result<(), SalesError> {
        self.post_child(SalesKind::Delivery, id, SalesStatus::Delivered, customer)
    }

    pub fn issue_invoice(&self, id: &str, customer: CustomerSnapshot) -> Result<(), SalesError> {
        self.post_child(SalesKind::Invoice, id, SalesStatus::Issued, customer)
    }

    pub fn void_delivery(&self, id: &str) -> Result<(), SalesError> {
        self.void_child(SalesKind::Delivery, id, SalesStatus::Delivered)
    }

    pub fn void_invoice(&self, id: &str) -> Result<(), SalesError> {
        self.void_child(SalesKind::Invoice, id, SalesStatus::Issued)
    }

    fn child_from_order(
        &self,
        kind: SalesKind,
        id: &str,
        customer: CustomerSnapshot,
        terms: u32,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        self.repo.atomically(|| {
            // The order's row serializes everything that takes its quantities.
            let order = self.header_locked(SalesKind::Order, id)?;
            expect(&order, SalesStatus::Confirmed)?;
            same_customer(&order, &customer)?;
            let mut lines = Vec::new();
            let mut available = false;
            for (line, delivered, invoiced) in self.repo.order_progress(id)? {
                let remaining = remaining(kind, &line, delivered, invoiced);
                available |= remaining > 0;
                let quantity = if kind == SalesKind::Delivery {
                    remaining
                } else {
                    delivered.saturating_sub(invoiced)
                };
                if quantity > 0 {
                    lines.push(child_line(&line, quantity));
                }
            }
            if !available {
                return Err(invalid("lines", "error.sales.noRemainingQuantity"));
            }
            let date = self.today(utc_offset_minutes)?;
            let due = if kind == SalesKind::Invoice {
                Some(due_date(&date, terms)?)
            } else {
                None
            };
            self.create_draft(
                kind,
                NewDocument {
                    source_id: Some(order.id),
                    tax_rate_bp: order.tax_rate_bp,
                    due_date: due,
                    lines,
                    ..NewDocument::draft(date, customer)
                },
                utc_offset_minutes,
            )
        })
    }

    fn save_child(
        &self,
        kind: SalesKind,
        id: &str,
        input: SalesChildDraftInput,
    ) -> Result<(), SalesError> {
        let expected = expected_version(input.expected_version);
        self.repo.atomically(|| {
            let order_id = source_id(&self.header(kind, id)?)?.to_owned();
            self.repo.lock(SalesKind::Order, &order_id)?;
            let mut doc = self.header_locked(kind, id)?;
            expect(&doc, SalesStatus::Draft)?;
            let order_id = source_id(&doc)?;
            let lines = self.child_lines(kind, order_id, &input.lines)?;
            if kind == SalesKind::Invoice {
                let due = input
                    .due_date
                    .ok_or_else(|| invalid("dueDate", "error.sales.date"))?;
                parse_date(&input.date, "date")?;
                parse_date(&due, "dueDate")?;
                not_before(&due, &input.date, "dueDate")?;
                doc.due_date = Some(due);
            }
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

    fn child_lines(
        &self,
        kind: SalesKind,
        order_id: &str,
        quantities: &[OrderQuantityInput],
    ) -> Result<Vec<Line>, SalesError> {
        let progress = self.repo.order_progress(order_id)?;
        let by_id: HashMap<_, _> = progress
            .iter()
            .map(|(line, delivered, invoiced)| {
                (
                    line.id.as_str(),
                    (line, remaining(kind, line, *delivered, *invoiced)),
                )
            })
            .collect();
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        for entry in quantities {
            let id = entry.order_line_id.as_str();
            let &(line, available) = by_id
                .get(id)
                .ok_or_else(|| invalid("lines", "error.sales.invalidOrderLine"))?;
            if !seen.insert(id) {
                return Err(invalid("lines", "error.sales.duplicateOrderLine"));
            }
            if entry.quantity > available {
                return Err(SalesError::OverQuantity {
                    line: line.description.clone(),
                });
            }
            if entry.quantity > 0 {
                lines.push(child_line(line, entry.quantity));
            }
        }
        Ok(lines)
    }

    fn post_child(
        &self,
        kind: SalesKind,
        id: &str,
        status: SalesStatus,
        customer: CustomerSnapshot,
    ) -> Result<(), SalesError> {
        self.repo.atomically(|| {
            let order_id = source_id(&self.header(kind, id)?)?.to_owned();
            let order = self.header_locked(SalesKind::Order, &order_id)?;
            let mut doc = self.header_locked(kind, id)?;
            expect(&doc, SalesStatus::Draft)?;
            same_customer(&doc, &customer)?;
            expect(&order, SalesStatus::Confirmed)?;
            let lines = self.repo.lines(kind, id)?;
            require_lines(&lines)?;
            let quantities = lines
                .into_iter()
                .map(|line| {
                    Ok(OrderQuantityInput {
                        order_line_id: line.order_line_id.ok_or(SalesError::NotFound)?,
                        quantity: line.quantity,
                    })
                })
                .collect::<Result<Vec<_>, SalesError>>()?;
            self.child_lines(kind, &order_id, &quantities)?;
            doc.customer = customer;
            self.status(kind, &doc, status)?;
            self.update_order_status(&order_id)
        })
    }

    fn void_child(&self, kind: SalesKind, id: &str, status: SalesStatus) -> Result<(), SalesError> {
        self.repo.atomically(|| {
            let order_id = source_id(&self.header(kind, id)?)?.to_owned();
            self.repo.lock(SalesKind::Order, &order_id)?;
            let doc = self.header_locked(kind, id)?;
            expect(&doc, status)?;
            if doc.paid_sen > 0 {
                return Err(invalid("invoice", "error.sales.invoiceHasPayments"));
            }
            self.status(kind, &doc, SalesStatus::Void)?;
            self.update_order_status(source_id(&doc)?)
        })
    }

    fn update_order_status(&self, id: &str) -> Result<(), SalesError> {
        let order = self.header(SalesKind::Order, id)?;
        let complete = self
            .repo
            .order_progress(id)?
            .iter()
            .all(|(line, delivered, invoiced)| {
                line.quantity == *delivered && line.quantity == *invoiced
            });
        let next = if complete {
            SalesStatus::Closed
        } else {
            SalesStatus::Confirmed
        };
        if order.status != next {
            self.status(SalesKind::Order, &order, next)?;
        }
        Ok(())
    }
}

fn remaining(kind: SalesKind, line: &Line, delivered: u32, invoiced: u32) -> u32 {
    line.quantity
        .saturating_sub(if kind == SalesKind::Delivery {
            delivered
        } else {
            invoiced
        })
}

fn child_line(line: &Line, quantity: u32) -> Line {
    Line {
        id: SalesId::new().to_string(),
        description: line.description.clone(),
        quantity,
        price_sen: line.price_sen,
        discount_bp: line.discount_bp,
        amount_sen: line_amount(quantity, line.price_sen, line.discount_bp),
        wristband: None,
        order_line_id: Some(line.id.clone()),
    }
}
