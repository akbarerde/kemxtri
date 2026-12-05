use std::collections::BTreeMap;

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_purchasing::{PurchaseItemSnapshot, Purchasing};
use serde::Serialize;

use super::{
    Aging, Groups, Period, Totals, TradeAgingReport, TradeAmounts, TradeReportDocument,
    TradeReportGroup, TradeReportTotals,
};

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PurchasingReportDto {
    totals: TradeReportTotals,
    bills: Vec<TradeReportDocument>,
    suppliers: Vec<TradeReportGroup>,
    items: Vec<PurchasingItemReportRow>,
    payables: TradeAgingReport,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PurchasingItemReportRow {
    item: PurchaseItemSnapshot,
    quantity: f64,
    amount_sen: String,
}

pub fn build(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    period: Period,
) -> Result<PurchasingReportDto, CommandError> {
    let purchasing = Purchasing::new(tx, clock, audit);
    let rows = purchasing.bill_report_rows(&period.from.to_string(), &period.to.to_string())?;
    let mut totals = Totals::default();
    let mut suppliers = Groups::default();
    let mut items = BTreeMap::new();
    let mut bills = Vec::with_capacity(rows.len());
    for row in rows {
        let bill = row.bill;
        let amounts = TradeAmounts {
            subtotal_sen: row.subtotal_sen,
            tax_sen: row.tax_sen,
            total_sen: bill.total_sen,
            paid_sen: bill.paid_sen,
        };
        totals.add(amounts);
        suppliers.add(
            Some(bill.supplier_id),
            Some(bill.supplier_code.clone()),
            Some(bill.supplier_name.clone()),
            amounts,
        );
        bills.push(TradeReportDocument {
            id: bill.id,
            number: bill.number,
            date: bill.date,
            party_code: bill.supplier_code,
            party_name: bill.supplier_name,
            amounts: amounts.dto(),
        });
        for line in row.lines {
            // A historical order may have used a different unit for the same item.
            let key = (line.item.id.clone(), line.item.uom.clone());
            let (item, qty, amount) = items
                .entry(key)
                .or_insert_with(|| (line.item.clone(), 0i64, 0i128));
            *item = line.item;
            *qty += line.quantity_milli;
            *amount += i128::from(line.amount_sen);
        }
    }
    let mut items: Vec<_> = items.into_values().collect();
    items.sort_by(|(a, _, _), (b, _, _)| a.code.cmp(&b.code).then_with(|| a.uom.cmp(&b.uom)));

    let mut payables = Aging::default();
    for bill in purchasing.open_bills(&period.to.to_string())? {
        payables.add(
            period.to,
            bill.id,
            bill.number,
            (bill.supplier_code, bill.supplier_name),
            bill.due_date,
            bill.total_sen - bill.paid_sen,
        )?;
    }
    Ok(PurchasingReportDto {
        totals: totals.dto(),
        bills,
        suppliers: suppliers.rows(),
        items: items
            .into_iter()
            .map(|(item, qty, amount)| PurchasingItemReportRow {
                item,
                quantity: qty as f64 / 1_000.0,
                amount_sen: amount.to_string(),
            })
            .collect(),
        payables: payables.dto(),
    })
}
