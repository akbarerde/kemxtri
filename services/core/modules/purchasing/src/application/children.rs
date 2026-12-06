//! Goods receipts and bills limit their drafts against the same order progress.

use std::collections::HashMap;

use kemxtri_kernel::message::Message;
use kemxtri_postgres::expected_version;

use super::facade::{require_status, same_supplier};
use crate::domain::{self, Amounts, date, due_date, rupiah, text, units};
use crate::infrastructure::lines::OrderLine;
use crate::infrastructure::postgres::{Header, NewDetails};
use crate::{
    GoodsReceiptDto, GoodsReceiptInput, PurchaseBillDto, PurchaseBillInput, PurchaseKind,
    PurchaseQuantityDto, PurchaseQuantityInput, PurchaseStatus, Purchasing, PurchasingError,
    ReceiptStockMove, ReceiptStockMoves, SupplierSnapshot,
};

type Quantities = HashMap<String, i64>;

impl Purchasing<'_, '_> {
    pub fn receipt_from_order(
        &self,
        order_id: &str,
        supplier: SupplierSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<GoodsReceiptDto, PurchasingError> {
        self.repo.atomically(|| {
            let order = self.sent_order(order_id)?;
            same_supplier(&order.supplier.id, &supplier)?;
            let lines = self.repo.order_lines(order_id)?;
            let quantities = default_quantities(&lines, PurchaseKind::Receipt);
            if quantities.is_empty() {
                return Err(PurchasingError::conflict(
                    "lines",
                    "error.purchasing.nothingToReceive",
                ));
            }
            let header = self.insert_new(
                NewDetails::Receipt { order_id },
                &self.local_date(utc_offset_minutes)?,
                supplier,
                String::new(),
                0,
                utc_offset_minutes,
            )?;
            self.repo
                .replace_quantities(PurchaseKind::Receipt, &header.id, &quantities)?;
            self.get_receipt(&header.id)
        })
    }

    pub fn get_receipt(&self, id: &str) -> Result<GoodsReceiptDto, PurchasingError> {
        let kind = PurchaseKind::Receipt;
        let header = self.repo.get(kind, id)?;
        let order_id = self.repo.order_of(kind, id)?;
        let lines = self.quantity_details(kind, &header, &order_id)?;
        Ok(GoodsReceiptDto {
            summary: header.summary(kind, ""),
            order_id,
            notes: header.notes,
            lines,
            version: header.version as f64,
        })
    }

    pub fn save_receipt(&self, id: &str, input: GoodsReceiptInput) -> Result<(), PurchasingError> {
        let expected = expected_version(input.expected_version);
        self.repo.atomically(|| {
            let kind = PurchaseKind::Receipt;
            let mut header = self.draft(kind, id)?;
            let order_id = self.repo.order_of(kind, id)?;
            let lines = self.repo.order_lines(&order_id)?;
            let quantities = parse_quantities(kind, &lines, &input.lines)?;
            header.date = date(&input.date, "date")?.to_string();
            header.notes = text(&input.notes, "notes", 500, false)?;
            if !self.repo.update_header(kind, &header, expected)? {
                return Err(PurchasingError::VersionConflict);
            }
            Ok(self.repo.replace_quantities(kind, id, &quantities)?)
        })
    }

    /// Issues a receipt and returns its costed movements. The caller commits
    /// this issuance and the associated Inventory writes together.
    pub fn receive(
        &self,
        id: &str,
        supplier: SupplierSnapshot,
    ) -> Result<ReceiptStockMoves, PurchasingError> {
        self.repo.atomically(|| {
            let kind = PurchaseKind::Receipt;
            let header = self.draft(kind, id)?;
            let order_id = self.repo.order_of(kind, id)?;
            self.sent_order(&order_id)?;
            let lines = self.repo.order_lines(&order_id)?;
            let quantities = self.repo.quantities(kind, id)?;
            validate_issue(kind, &lines, &quantities)?;
            let movements = stock_moves(&header.number, &lines, &quantities)?;
            self.issue(kind, header, PurchaseStatus::Received, supplier)?;
            self.refresh_order_status(&order_id)?;
            Ok(movements)
        })
    }

    /// Marks a receipt void and returns exact Inventory movement values.
    /// The caller rolls back the void if any movement cannot be reversed.
    pub fn void_receipt(&self, id: &str) -> Result<ReceiptStockMoves, PurchasingError> {
        self.repo.atomically(|| {
            let kind = PurchaseKind::Receipt;
            let header = self.locked(kind, id)?;
            require_status(
                &header,
                PurchaseStatus::Received,
                "error.purchasing.receiptNotReceived",
            )?;
            let order_id = self.repo.order_of(kind, id)?;
            let lines = self.repo.order_lines(&order_id)?;
            let quantities = self.repo.quantities(kind, id)?;
            let mut movements = stock_moves(&header.number, &lines, &quantities)?;
            movements.lines.reverse();
            self.repo.set_status(kind, id, PurchaseStatus::Void)?;
            self.refresh_order_status(&order_id)?;
            Ok(movements)
        })
    }

    pub fn bill_from_order(
        &self,
        order_id: &str,
        supplier: SupplierSnapshot,
        utc_offset_minutes: i32,
    ) -> Result<PurchaseBillDto, PurchasingError> {
        self.repo.atomically(|| {
            let kind = PurchaseKind::Bill;
            let order = self.sent_order(order_id)?;
            same_supplier(&order.supplier.id, &supplier)?;
            let lines = self.repo.order_lines(order_id)?;
            if lines.iter().all(|line| available(kind, line) == 0) {
                return Err(PurchasingError::conflict(
                    "lines",
                    "error.purchasing.nothingToBill",
                ));
            }
            let today = self.local_date(utc_offset_minutes)?;
            let due = due_date(date(&today, "date")?, supplier.payment_terms_days)?.to_string();
            let quantities = default_quantities(&lines, kind);
            let (_, rate) = self.repo.order_fields(order_id)?;
            let amounts = bill_amounts(&lines, &quantities, rate)?;
            let header = self.insert_new(
                NewDetails::Bill {
                    order_id,
                    due_date: &due,
                },
                &today,
                supplier,
                String::new(),
                amounts.total,
                utc_offset_minutes,
            )?;
            self.repo
                .replace_quantities(kind, &header.id, &quantities)?;
            self.get_bill(&header.id, &today)
        })
    }

    pub fn get_bill(&self, id: &str, today: &str) -> Result<PurchaseBillDto, PurchasingError> {
        date(today, "today")?;
        let kind = PurchaseKind::Bill;
        let header = self.repo.get(kind, id)?;
        let order_id = self.repo.order_of(kind, id)?;
        let invoice_number = self.repo.bill_invoice_number(id)?;
        let (_, rate) = self.repo.order_fields(&order_id)?;
        let lines = self.repo.order_lines(&order_id)?;
        let quantities = self.repo.quantities(kind, id)?;
        let amounts = bill_amounts(&lines, &quantities, rate)?;
        let lines = quantity_details(kind, &header, lines, &quantities)?;
        let outstanding = if header.status == PurchaseStatus::Posted {
            header.total_sen - header.paid_sen
        } else {
            0
        };
        Ok(PurchaseBillDto {
            summary: header.summary(kind, today),
            order_id,
            due_date: header.due_date.unwrap_or_default(),
            invoice_number,
            notes: header.notes,
            amounts: amounts.dto(),
            paid: rupiah(header.paid_sen),
            outstanding: rupiah(outstanding),
            lines,
            version: header.version as f64,
        })
    }

    pub fn save_bill(&self, id: &str, input: PurchaseBillInput) -> Result<(), PurchasingError> {
        let expected = expected_version(input.expected_version);
        self.repo.atomically(|| {
            let kind = PurchaseKind::Bill;
            let mut header = self.draft(kind, id)?;
            let order_id = self.repo.order_of(kind, id)?;
            let lines = self.repo.order_lines(&order_id)?;
            let (_, rate) = self.repo.order_fields(&order_id)?;
            let quantities = parse_quantities(kind, &lines, &input.lines)?;
            let bill_date = date(&input.date, "date")?;
            let due = match input.due_date {
                Some(due) => date(&due, "dueDate")?,
                None => due_date(bill_date, header.supplier.payment_terms_days)?,
            };
            if due < bill_date {
                return Err(PurchasingError::invalid(
                    "dueDate",
                    "error.purchasing.dueBeforeDate",
                ));
            }
            let invoice_number = text(&input.invoice_number, "invoiceNumber", 60, false)?;
            header.date = bill_date.to_string();
            header.notes = text(&input.notes, "notes", 500, false)?;
            let amounts = bill_amounts(&lines, &quantities, rate)?;
            if !self.repo.update_header(kind, &header, expected)? {
                return Err(PurchasingError::VersionConflict);
            }
            self.repo
                .save_bill_fields(id, &due.to_string(), &invoice_number, amounts.total)?;
            Ok(self.repo.replace_quantities(kind, id, &quantities)?)
        })
    }

    pub fn post_bill(&self, id: &str, supplier: SupplierSnapshot) -> Result<(), PurchasingError> {
        self.repo.atomically(|| {
            let kind = PurchaseKind::Bill;
            let header = self.draft(kind, id)?;
            let order_id = self.repo.order_of(kind, id)?;
            self.sent_order(&order_id)?;
            text(
                &self.repo.bill_invoice_number(id)?,
                "invoiceNumber",
                60,
                true,
            )?;
            validate_issue(
                kind,
                &self.repo.order_lines(&order_id)?,
                &self.repo.quantities(kind, id)?,
            )?;
            self.issue(kind, header, PurchaseStatus::Posted, supplier)?;
            self.refresh_order_status(&order_id)
        })
    }

    pub fn void_bill(&self, id: &str) -> Result<(), PurchasingError> {
        self.repo.atomically(|| {
            let kind = PurchaseKind::Bill;
            let header = self.locked(kind, id)?;
            require_status(
                &header,
                PurchaseStatus::Posted,
                "error.purchasing.billNotPosted",
            )?;
            if self.repo.has_recorded_payments(id)? {
                return Err(PurchasingError::conflict(
                    "status",
                    "error.purchasing.billHasPayments",
                ));
            }
            let order_id = self.repo.order_of(kind, id)?;
            self.repo.set_status(kind, id, PurchaseStatus::Void)?;
            self.refresh_order_status(&order_id)
        })
    }

    fn sent_order(&self, order_id: &str) -> Result<Header, PurchasingError> {
        let order = self.repo.get_locked(PurchaseKind::Order, order_id)?;
        require_status(
            &order,
            PurchaseStatus::Sent,
            "error.purchasing.orderNotSent",
        )?;
        Ok(order)
    }

    fn quantity_details(
        &self,
        kind: PurchaseKind,
        header: &Header,
        order_id: &str,
    ) -> Result<Vec<PurchaseQuantityDto>, PurchasingError> {
        quantity_details(
            kind,
            header,
            self.repo.order_lines(order_id)?,
            &self.repo.quantities(kind, &header.id)?,
        )
    }
}

fn available(kind: PurchaseKind, line: &OrderLine) -> i64 {
    line.quantity_milli
        - match kind {
            PurchaseKind::Receipt => line.received_milli,
            _ => line.billed_milli,
        }
}

fn default_quantities(lines: &[OrderLine], kind: PurchaseKind) -> Quantities {
    lines
        .iter()
        .filter_map(|line| {
            let qty = match kind {
                PurchaseKind::Receipt => available(kind, line),
                _ => line.received_milli - line.billed_milli,
            };
            (qty > 0).then(|| (line.id.clone(), qty))
        })
        .collect()
}

fn parse_quantities(
    kind: PurchaseKind,
    lines: &[OrderLine],
    inputs: &[PurchaseQuantityInput],
) -> Result<Quantities, PurchasingError> {
    let lines: HashMap<_, _> = lines.iter().map(|line| (line.id.as_str(), line)).collect();
    let mut quantities = HashMap::with_capacity(inputs.len());
    for input in inputs {
        let line = lines
            .get(input.order_line_id.as_str())
            .ok_or_else(bad_line)?;
        let qty = domain::quantity(input.quantity, &line.item.uom)?;
        check_available(qty, available(kind, line))?;
        if quantities
            .insert(input.order_line_id.clone(), qty)
            .is_some()
        {
            return Err(bad_line());
        }
    }
    Ok(quantities)
}

fn validate_issue(
    kind: PurchaseKind,
    lines: &[OrderLine],
    quantities: &Quantities,
) -> Result<(), PurchasingError> {
    if quantities.is_empty() {
        return Err(PurchasingError::invalid(
            "lines",
            "error.purchasing.linesRequired",
        ));
    }
    for line in lines {
        if let Some(&qty) = quantities.get(&line.id) {
            check_available(qty, available(kind, line))?;
        }
    }
    Ok(())
}

fn check_available(qty: i64, maximum: i64) -> Result<(), PurchasingError> {
    if qty > maximum {
        return Err(PurchasingError::Conflict {
            field: "quantity",
            message: Message::new("error.purchasing.quantityLimit")
                .with("available", units(maximum)),
        });
    }
    Ok(())
}

fn bad_line() -> PurchasingError {
    PurchasingError::invalid("lines", "error.purchasing.invalidLine")
}

fn quantity_details(
    kind: PurchaseKind,
    header: &Header,
    lines: Vec<OrderLine>,
    quantities: &Quantities,
) -> Result<Vec<PurchaseQuantityDto>, PurchasingError> {
    lines
        .into_iter()
        .filter(|line| header.status == PurchaseStatus::Draft || quantities.contains_key(&line.id))
        .map(|line| {
            let qty = quantities.get(&line.id).copied().unwrap_or_default();
            let max = available(kind, &line);
            let amount = line.amount(qty)?;
            Ok(PurchaseQuantityDto {
                order_line_id: line.id,
                item: line.item,
                description: line.description,
                quantity: units(qty),
                available: units(max),
                unit_price: rupiah(line.unit_price_sen),
                discount_bp: line.discount_bp,
                amount: rupiah(amount),
            })
        })
        .collect()
}

fn bill_amounts(
    lines: &[OrderLine],
    quantities: &Quantities,
    rate: Option<u32>,
) -> Result<Amounts, PurchasingError> {
    Amounts::sum(
        lines
            .iter()
            .filter_map(|line| quantities.get(&line.id).map(|&qty| line.amount(qty))),
        rate,
    )
}

pub(super) fn stock_moves(
    reference: &str,
    lines: &[OrderLine],
    quantities: &Quantities,
) -> Result<ReceiptStockMoves, PurchasingError> {
    let lines = lines
        .iter()
        .filter_map(|line| {
            quantities.get(&line.id).map(|&qty| {
                // The exact net amount of the received quantity (as a bill of
                // the same quantity computes it), never a rounded unit cost
                // multiplied back, so stock value and GR/IR clear to the sen.
                let value = line.amount(qty)?;
                Ok(ReceiptStockMove {
                    item_id: line.item.id.clone(),
                    uom: line.item.uom.clone(),
                    quantity: units(qty),
                    unit_cost_sen: domain::net_unit_cost(value, qty),
                    value_sen: value,
                })
            })
        })
        .collect::<Result<_, PurchasingError>>()?;
    Ok(ReceiptStockMoves {
        reference: reference.to_owned(),
        lines,
    })
}
