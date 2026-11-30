use super::{Sales, source_id};
use crate::{ProjectSnapshot, SalesError, SalesKind, SalesStatus};

pub struct InvoiceAmounts {
    pub number: String,
    pub date: String,
    pub customer_name: String,
    pub subtotal_sen: i64,
    pub tax_sen: i64,
    pub total_sen: i64,
}

pub struct PaymentPosting {
    pub invoice_id: String,
    pub number: String,
    pub date: String,
    pub invoice_number: String,
    pub customer_name: String,
    pub amount_sen: i64,
}

pub struct InvoiceReportRow {
    pub id: String,
    pub number: String,
    pub date: String,
    pub due_date: String,
    pub customer_id: String,
    pub customer_code: String,
    pub customer_name: String,
    pub project: Option<ProjectSnapshot>,
    pub subtotal_sen: i64,
    pub tax_sen: i64,
    pub total_sen: i64,
    pub paid_sen: i64,
    pub status: SalesStatus,
}

impl Sales<'_, '_> {
    pub fn invoice_amounts(&self, id: &str) -> Result<InvoiceAmounts, SalesError> {
        let invoice = self.header(SalesKind::Invoice, id)?;
        Ok(InvoiceAmounts {
            number: invoice.number,
            date: invoice.date,
            customer_name: invoice.customer.name,
            subtotal_sen: invoice.amounts.subtotal,
            tax_sen: invoice.amounts.tax,
            total_sen: invoice.amounts.total,
        })
    }

    pub fn payment_posting(&self, id: &str) -> Result<PaymentPosting, SalesError> {
        let payment = self.header(SalesKind::Payment, id)?;
        let invoice = self.header(SalesKind::Invoice, source_id(&payment)?)?;
        Ok(PaymentPosting {
            invoice_id: invoice.id.clone(),
            number: payment.number,
            date: payment.date,
            invoice_number: invoice.number,
            customer_name: payment.customer.name,
            amount_sen: payment.amounts.total,
        })
    }

    pub fn invoice_report_rows(
        &self,
        from: &str,
        to: &str,
        as_of: &str,
    ) -> Result<Vec<InvoiceReportRow>, SalesError> {
        Ok(self.repo.invoice_report_rows(Some(from), to, as_of)?)
    }

    pub fn open_invoices(&self, as_of: &str) -> Result<Vec<InvoiceReportRow>, SalesError> {
        let mut rows = self.repo.invoice_report_rows(None, as_of, as_of)?;
        rows.retain(|row| row.total_sen > row.paid_sen);
        Ok(rows)
    }
}
