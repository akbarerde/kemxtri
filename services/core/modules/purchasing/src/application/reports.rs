use crate::{
    PurchaseItemSnapshot, PurchaseKind, PurchaseStatus, Purchasing, PurchasingError,
    domain::Amounts, infrastructure::postgres::Header,
};

pub struct BillPosting {
    pub order_id: String,
    pub number: String,
    pub date: String,
    pub supplier_name: String,
    pub subtotal_sen: i64,
    pub tax_sen: i64,
    pub total_sen: i64,
}

/// A finalized receipt (its stock value) or posted bill (its total) of an
/// order: what the ledger expects to find an entry for.
pub struct OrderPosting {
    pub kind: PurchaseKind,
    pub id: String,
    pub value_sen: i64,
}

pub struct PaymentMadePosting {
    pub order_id: String,
    pub bill_id: String,
    pub number: String,
    pub date: String,
    pub bill_number: String,
    pub supplier_name: String,
    pub amount_sen: i64,
}

pub struct ReceiptPosting {
    pub order_id: String,
    pub number: String,
    pub date: String,
    pub supplier_name: String,
}

pub struct BillReportHeader {
    pub id: String,
    pub number: String,
    pub date: String,
    pub due_date: String,
    pub supplier_id: String,
    pub supplier_code: String,
    pub supplier_name: String,
    pub total_sen: i64,
    pub paid_sen: i64,
}

pub struct BillReportRow {
    pub bill: BillReportHeader,
    pub subtotal_sen: i64,
    pub tax_sen: i64,
    pub lines: Vec<BillReportLine>,
}

pub struct BillReportLine {
    pub item: PurchaseItemSnapshot,
    pub quantity_milli: i64,
    pub amount_sen: i64,
}

impl Purchasing<'_, '_> {
    pub fn bill_posting(&self, id: &str) -> Result<BillPosting, PurchasingError> {
        let header = self.repo.get(PurchaseKind::Bill, id)?;
        let order_id = self.repo.order_of(PurchaseKind::Bill, id)?;
        let (amounts, _) = self.bill_costs(id, &order_id)?;
        Ok(BillPosting {
            order_id,
            number: header.number,
            date: header.date,
            supplier_name: header.supplier.name,
            subtotal_sen: amounts.subtotal,
            tax_sen: amounts.tax,
            total_sen: amounts.total,
        })
    }

    pub fn payment_posting(&self, id: &str) -> Result<PaymentMadePosting, PurchasingError> {
        let header = self.repo.get(PurchaseKind::Payment, id)?;
        let (bill_id, _, _) = self.repo.payment_fields(id)?;
        let bill = self.repo.get(PurchaseKind::Bill, &bill_id)?;
        Ok(PaymentMadePosting {
            order_id: self.repo.order_of(PurchaseKind::Bill, &bill_id)?,
            bill_id,
            number: header.number,
            date: header.date,
            bill_number: bill.number,
            supplier_name: header.supplier.name,
            amount_sen: header.total_sen,
        })
    }

    pub fn order_postings(&self, order_id: &str) -> Result<Vec<OrderPosting>, PurchasingError> {
        let lines = self.repo.order_lines(order_id)?;
        let mut postings = Vec::new();
        for receipt in self.repo.list(PurchaseKind::Receipt, Some(order_id))? {
            if receipt.status == PurchaseStatus::Received {
                let quantities = self.repo.quantities(PurchaseKind::Receipt, &receipt.id)?;
                let moves = super::children::stock_moves(&receipt.number, &lines, &quantities)?;
                postings.push(OrderPosting {
                    kind: PurchaseKind::Receipt,
                    value_sen: moves.lines.iter().map(|line| line.value_sen).sum(),
                    id: receipt.id,
                });
            }
        }
        for bill in self.repo.list(PurchaseKind::Bill, Some(order_id))? {
            if bill.status == PurchaseStatus::Posted {
                postings.push(OrderPosting {
                    kind: PurchaseKind::Bill,
                    value_sen: bill.total_sen,
                    id: bill.id,
                });
            }
        }
        Ok(postings)
    }

    pub fn receipt_posting(&self, id: &str) -> Result<ReceiptPosting, PurchasingError> {
        let header = self.repo.get(PurchaseKind::Receipt, id)?;
        Ok(ReceiptPosting {
            order_id: self.repo.order_of(PurchaseKind::Receipt, id)?,
            number: header.number,
            date: header.date,
            supplier_name: header.supplier.name,
        })
    }

    pub fn order_status(&self, id: &str) -> Result<PurchaseStatus, PurchasingError> {
        Ok(self.repo.get(PurchaseKind::Order, id)?.status)
    }

    pub fn bill_report_rows(
        &self,
        from: &str,
        to: &str,
    ) -> Result<Vec<BillReportRow>, PurchasingError> {
        self.repo
            .bill_report_headers(Some(from), to)?
            .into_iter()
            .map(|header| {
                let order_id = self.repo.order_of(PurchaseKind::Bill, &header.id)?;
                let (amounts, lines) = self.bill_costs(&header.id, &order_id)?;
                Ok(BillReportRow {
                    bill: header.into(),
                    subtotal_sen: amounts.subtotal,
                    tax_sen: amounts.tax,
                    lines,
                })
            })
            .collect()
    }

    pub fn open_bills(&self, as_of: &str) -> Result<Vec<BillReportHeader>, PurchasingError> {
        Ok(self
            .repo
            .bill_report_headers(None, as_of)?
            .into_iter()
            .filter(|header| header.total_sen > header.paid_sen)
            .map(BillReportHeader::from)
            .collect())
    }

    fn bill_costs(
        &self,
        id: &str,
        order_id: &str,
    ) -> Result<(Amounts, Vec<BillReportLine>), PurchasingError> {
        let (_, rate) = self.repo.order_fields(order_id)?;
        let quantities = self.repo.quantities(PurchaseKind::Bill, id)?;
        let lines = self
            .repo
            .order_lines(order_id)?
            .into_iter()
            .filter_map(|line| {
                let quantity_milli = *quantities.get(&line.id)?;
                Some(
                    line.amount(quantity_milli)
                        .map(|amount_sen| BillReportLine {
                            item: line.item,
                            quantity_milli,
                            amount_sen,
                        }),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let amounts = Amounts::sum(lines.iter().map(|line| Ok(line.amount_sen)), rate)?;
        Ok((amounts, lines))
    }
}

impl From<Header> for BillReportHeader {
    fn from(header: Header) -> Self {
        Self {
            id: header.id,
            number: header.number,
            date: header.date,
            due_date: header.due_date.unwrap_or_default(),
            supplier_id: header.supplier.id,
            supplier_code: header.supplier.code,
            supplier_name: header.supplier.name,
            total_sen: header.total_sen,
            paid_sen: header.paid_sen,
        }
    }
}
