use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_sales::Sales;
use serde::Serialize;

use super::{
    Aging, Groups, Period, Totals, TradeAgingReport, TradeAmounts, TradeReportDocument,
    TradeReportGroup, TradeReportTotals,
};

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct SalesReportDto {
    totals: TradeReportTotals,
    invoices: Vec<TradeReportDocument>,
    customers: Vec<TradeReportGroup>,
    projects: Vec<TradeReportGroup>,
    receivables: TradeAgingReport,
}

pub fn build(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    period: Period,
) -> Result<SalesReportDto, CommandError> {
    let sales = Sales::new(tx, clock, audit);
    let from = period.from.to_string();
    let to = period.to.to_string();
    let rows = sales.invoice_report_rows(&from, &to, &to)?;
    let mut totals = Totals::default();
    let mut customers = Groups::default();
    let mut projects = Groups::default();
    let mut invoices = Vec::with_capacity(rows.len());
    for row in rows {
        let amounts = TradeAmounts {
            subtotal_sen: row.subtotal_sen,
            tax_sen: row.tax_sen,
            total_sen: row.total_sen,
            paid_sen: row.paid_sen,
        };
        totals.add(amounts);
        customers.add(
            Some(row.customer_id),
            Some(row.customer_code.clone()),
            Some(row.customer_name.clone()),
            amounts,
        );
        let (project_id, project_name) = row
            .project
            .map(|p| (Some(p.id), Some(p.name)))
            .unwrap_or_default();
        projects.add(project_id, None, project_name, amounts);
        invoices.push(TradeReportDocument {
            id: row.id,
            number: row.number,
            date: row.date,
            party_code: row.customer_code,
            party_name: row.customer_name,
            amounts: amounts.dto(),
        });
    }

    let mut receivables = Aging::default();
    for row in sales.open_invoices(&to)? {
        receivables.add(
            period.to,
            row.id,
            row.number,
            (row.customer_code, row.customer_name),
            row.due_date,
            row.total_sen - row.paid_sen,
        )?;
    }
    Ok(SalesReportDto {
        totals: totals.dto(),
        invoices,
        customers: customers.rows(),
        projects: projects.rows(),
        receivables: receivables.dto(),
    })
}
