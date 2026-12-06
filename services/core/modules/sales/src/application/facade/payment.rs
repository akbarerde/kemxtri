//! Receipts for an issued invoice.

use super::{NewDocument, Sales, expect, invalid, same_customer};
use crate::{
    CustomerSnapshot, SalesError, SalesKind, SalesPaymentInput, SalesStatus,
    domain::{money, parse_date, rupiah, text},
};

impl Sales<'_, '_> {
    pub fn record_payment(
        &self,
        invoice_id: &str,
        customer: CustomerSnapshot,
        input: SalesPaymentInput,
        utc_offset_minutes: i32,
    ) -> Result<String, SalesError> {
        let amount = money(input.amount, "amount")?;
        if amount == 0 {
            return Err(invalid("amount", "error.sales.positivePayment"));
        }
        parse_date(&input.date, "date")?;
        let reference = text(
            &input.reference,
            "reference",
            "error.label.reference",
            0,
            60,
        )?;
        let notes = text(&input.notes, "notes", "error.label.notes", 0, 500)?;
        self.repo.atomically(|| {
            let invoice = self.header_locked(SalesKind::Invoice, invoice_id)?;
            expect(&invoice, SalesStatus::Issued)?;
            same_customer(&invoice, &customer)?;
            let outstanding = invoice.amounts.total - invoice.paid_sen;
            if amount > outstanding {
                return Err(SalesError::OverPayment {
                    outstanding: rupiah(outstanding),
                });
            }
            let draft = NewDocument {
                source_id: Some(invoice.id),
                notes,
                ..NewDocument::draft(input.date, customer)
            };
            let mut payment = self.draft_header(draft, self.clock.now_unix_ms());
            payment.status = SalesStatus::Recorded;
            payment.amounts.total = amount;
            payment.method = Some(input.method);
            payment.reference = reference;
            self.insert(SalesKind::Payment, payment, &[], utc_offset_minutes)
        })
    }

    pub fn void_payment(&self, id: &str) -> Result<(), SalesError> {
        self.transition(
            SalesKind::Payment,
            id,
            SalesStatus::Recorded,
            SalesStatus::Void,
        )
    }
}
