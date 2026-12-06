//! Draft purchase orders, shared numbering and document navigation.

use std::collections::HashMap;

use kemxtri_kernel::clock::Clock;
use kemxtri_kernel::uuid::Uuid;
use kemxtri_postgres::{Audit, Tx, expected_version};

use crate::domain::{self, Amounts, date, rupiah, text, units};
use crate::infrastructure::lines::OrderLine;
use crate::infrastructure::postgres::{Documents, Header, NewDetails};
use crate::{
    PurchaseItemSnapshot, PurchaseKind, PurchaseOrderDto, PurchaseOrderInput, PurchaseOrderLineDto,
    PurchaseStatus, PurchaseSummaryDto, PurchasingError, SupplierSnapshot,
};

pub struct Purchasing<'a, 'b> {
    pub(super) repo: Documents<'a, 'b>,
    clock: &'a dyn Clock,
}

impl<'a, 'b> Purchasing<'a, 'b> {
    /// The facade over `tx`; writes record `audit` as who changed them.
    pub fn new(tx: &'a Tx<'b>, clock: &'a dyn Clock, audit: &'a Audit) -> Self {
        Self {
            repo: Documents { tx, audit },
            clock,
        }
    }

    pub fn local_date(&self, utc_offset_minutes: i32) -> Result<String, PurchasingError> {
        Ok(domain::today(self.clock.now_unix_ms(), utc_offset_minutes)?.to_string())
    }

    pub fn list_documents(
        &self,
        kind: PurchaseKind,
        today: &str,
    ) -> Result<Vec<PurchaseSummaryDto>, PurchasingError> {
        date(today, "today")?;
        self.summaries(kind, None, today)
    }

    pub fn get_order(&self, id: &str) -> Result<PurchaseOrderDto, PurchasingError> {
        let header = self.repo.get(PurchaseKind::Order, id)?;
        let (expected_date, tax_rate) = self.repo.order_fields(id)?;
        let lines = self.repo.order_lines(id)?;
        let amounts = order_amounts(&lines, tax_rate)?;
        Ok(PurchaseOrderDto {
            summary: header.summary(PurchaseKind::Order, ""),
            notes: header.notes,
            expected_date,
            amounts: amounts.dto(),
            lines: order_line_dtos(lines)?,
            version: header.version as f64,
        })
    }

    pub fn create_order(
        &self,
        input: PurchaseOrderInput,
        supplier: SupplierSnapshot,
        items: &[PurchaseItemSnapshot],
        utc_offset_minutes: i32,
    ) -> Result<PurchaseOrderDto, PurchasingError> {
        let order = OrderDraft::parse(input, &supplier, items)?;
        self.repo.atomically(|| {
            let header = self.insert_new(
                NewDetails::Order {
                    expected_date: order.expected_date.as_deref(),
                    tax_rate_bp: order.tax_rate_bp,
                },
                &order.date,
                supplier,
                order.notes,
                order.total,
                utc_offset_minutes,
            )?;
            self.repo.replace_order_lines(&header.id, &order.lines)?;
            self.get_order(&header.id)
        })
    }

    pub fn save_order(
        &self,
        id: &str,
        input: PurchaseOrderInput,
        supplier: SupplierSnapshot,
        items: &[PurchaseItemSnapshot],
    ) -> Result<(), PurchasingError> {
        let expected = expected_version(input.expected_version);
        self.repo.atomically(|| {
            let mut header = self.draft(PurchaseKind::Order, id)?;
            let order = OrderDraft::parse(input, &supplier, items)?;
            header.date = order.date;
            header.notes = order.notes;
            header.supplier = supplier;
            if !self
                .repo
                .update_header(PurchaseKind::Order, &header, expected)?
            {
                return Err(PurchasingError::VersionConflict);
            }
            self.repo.save_order_fields(
                id,
                order.expected_date.as_deref(),
                order.tax_rate_bp,
                order.total,
            )?;
            Ok(self.repo.replace_order_lines(id, &order.lines)?)
        })
    }

    pub fn send_order(&self, id: &str, supplier: SupplierSnapshot) -> Result<(), PurchasingError> {
        self.repo.atomically(|| {
            let header = self.draft(PurchaseKind::Order, id)?;
            if self.repo.order_lines(id)?.is_empty() {
                return Err(PurchasingError::invalid(
                    "lines",
                    "error.purchasing.linesRequired",
                ));
            }
            self.issue(PurchaseKind::Order, header, PurchaseStatus::Sent, supplier)
        })
    }

    pub fn cancel_order(&self, id: &str) -> Result<(), PurchasingError> {
        self.repo.atomically(|| {
            let order = self.repo.get_locked(PurchaseKind::Order, id)?;
            if self
                .repo
                .order_lines(id)?
                .iter()
                .any(|line| line.received_milli > 0 || line.billed_milli > 0)
            {
                return Err(PurchasingError::conflict(
                    "status",
                    "error.purchasing.orderHasActivity",
                ));
            }
            require_status(
                &order,
                PurchaseStatus::Sent,
                "error.purchasing.orderNotSent",
            )?;
            // Drafts made from the order could never be received or posted
            // once it is cancelled; drop them (numbers stay reserved).
            for (kind, draft) in self.repo.draft_children(id)? {
                self.repo.delete_draft(kind, &draft)?;
            }
            Ok(self
                .repo
                .set_status(PurchaseKind::Order, id, PurchaseStatus::Cancelled)?)
        })
    }

    pub fn delete_draft(&self, kind: PurchaseKind, id: &str) -> Result<(), PurchasingError> {
        self.repo.atomically(|| {
            self.draft(kind, id)?;
            self.repo.clear_lines(kind, id)?;
            Ok(self.repo.delete_draft(kind, id)?)
        })
    }

    pub fn order_progress(
        &self,
        order_id: &str,
    ) -> Result<Vec<PurchaseOrderLineDto>, PurchasingError> {
        self.repo.get(PurchaseKind::Order, order_id)?;
        order_line_dtos(self.repo.order_lines(order_id)?)
    }

    pub fn related_documents(
        &self,
        kind: PurchaseKind,
        id: &str,
        today: &str,
    ) -> Result<Vec<PurchaseSummaryDto>, PurchasingError> {
        date(today, "today")?;
        self.repo.get(kind, id)?;
        let mut related = Vec::new();
        match kind {
            PurchaseKind::Order => {
                related.extend(self.summaries(PurchaseKind::Receipt, Some(id), today)?);
                related.extend(self.summaries(PurchaseKind::Bill, Some(id), today)?);
            }
            PurchaseKind::Receipt | PurchaseKind::Bill => {
                let order = self.repo.order_of(kind, id)?;
                related.push(
                    self.repo
                        .get(PurchaseKind::Order, &order)?
                        .summary(PurchaseKind::Order, today),
                );
                if kind == PurchaseKind::Bill {
                    related.extend(self.summaries(PurchaseKind::Payment, Some(id), today)?);
                }
            }
            PurchaseKind::Payment => {
                let (bill, _, _) = self.repo.payment_fields(id)?;
                related.push(
                    self.repo
                        .get(PurchaseKind::Bill, &bill)?
                        .summary(PurchaseKind::Bill, today),
                );
            }
        }
        Ok(related)
    }

    pub fn supplier_references(&self, id: &str) -> Result<u32, PurchasingError> {
        Ok(self.repo.supplier_references(id)?)
    }

    pub fn supplier_id(&self, kind: PurchaseKind, id: &str) -> Result<String, PurchasingError> {
        Ok(self.repo.get(kind, id)?.supplier.id)
    }

    pub fn item_references(&self, id: &str) -> Result<u32, PurchasingError> {
        Ok(self.repo.item_references(id)?)
    }

    fn summaries(
        &self,
        kind: PurchaseKind,
        parent: Option<&str>,
        today: &str,
    ) -> Result<Vec<PurchaseSummaryDto>, PurchasingError> {
        Ok(self
            .repo
            .list(kind, parent)?
            .iter()
            .map(|row| row.summary(kind, today))
            .collect())
    }

    pub(super) fn insert_new(
        &self,
        details: NewDetails<'_>,
        date: &str,
        supplier: SupplierSnapshot,
        notes: String,
        total_sen: i64,
        utc_offset_minutes: i32,
    ) -> Result<Header, PurchasingError> {
        let year = domain::today(self.clock.now_unix_ms(), utc_offset_minutes)?.year();
        let kind = details.kind();
        let sequence = self.repo.next_sequence(kind, year)?;
        let header = Header {
            id: Uuid::now_v7().to_string(),
            number: format!("{}-{year:04}-{sequence:04}", kind.prefix()),
            date: date.to_owned(),
            status: if kind == PurchaseKind::Payment {
                PurchaseStatus::Recorded
            } else {
                PurchaseStatus::Draft
            },
            supplier,
            notes,
            total_sen,
            paid_sen: 0,
            due_date: None,
            version: 1,
        };
        self.repo.insert(&header, year, sequence, details)?;
        Ok(header)
    }

    /// The draft with its row locked. A receipt or bill is locked after its
    /// order, so every flow takes the two in one order.
    pub(super) fn draft(&self, kind: PurchaseKind, id: &str) -> Result<Header, PurchasingError> {
        let header = self.locked(kind, id)?;
        require_status(
            &header,
            PurchaseStatus::Draft,
            "error.purchasing.draftRequired",
        )?;
        Ok(header)
    }

    /// The document with its row locked, after its order's.
    pub(super) fn locked(&self, kind: PurchaseKind, id: &str) -> Result<Header, PurchasingError> {
        self.repo.get(kind, id)?;
        if matches!(kind, PurchaseKind::Receipt | PurchaseKind::Bill) {
            let order = self.repo.order_of(kind, id)?;
            self.repo.lock(PurchaseKind::Order, &order)?;
        }
        self.repo.get_locked(kind, id)
    }

    pub(super) fn issue(
        &self,
        kind: PurchaseKind,
        mut header: Header,
        status: PurchaseStatus,
        supplier: SupplierSnapshot,
    ) -> Result<(), PurchasingError> {
        same_supplier(&header.supplier.id, &supplier)?;
        header.supplier = supplier;
        header.status = status;
        self.repo.update_header(kind, &header, None)?;
        Ok(())
    }

    pub(super) fn refresh_order_status(&self, order_id: &str) -> Result<(), PurchasingError> {
        let order = self.repo.get(PurchaseKind::Order, order_id)?;
        let complete = self.repo.order_lines(order_id)?.iter().all(|line| {
            line.received_milli == line.quantity_milli && line.billed_milli == line.quantity_milli
        });
        let status = if complete {
            PurchaseStatus::Closed
        } else {
            PurchaseStatus::Sent
        };
        if order.status != status {
            self.repo
                .set_status(PurchaseKind::Order, order_id, status)?;
        }
        Ok(())
    }
}

pub(super) fn require_status(
    header: &Header,
    status: PurchaseStatus,
    key: &'static str,
) -> Result<(), PurchasingError> {
    if header.status != status {
        return Err(PurchasingError::conflict("status", key));
    }
    Ok(())
}

pub(super) fn same_supplier(id: &str, supplier: &SupplierSnapshot) -> Result<(), PurchasingError> {
    if id != supplier.id {
        return Err(PurchasingError::invalid(
            "supplierId",
            "error.purchasing.activeSupplier",
        ));
    }
    Ok(())
}

struct OrderDraft {
    date: String,
    expected_date: Option<String>,
    notes: String,
    tax_rate_bp: Option<u32>,
    total: i64,
    lines: Vec<OrderLine>,
}

impl OrderDraft {
    fn parse(
        input: PurchaseOrderInput,
        supplier: &SupplierSnapshot,
        items: &[PurchaseItemSnapshot],
    ) -> Result<Self, PurchasingError> {
        same_supplier(&input.supplier_id, supplier)?;
        let expected_date = input
            .expected_date
            .as_deref()
            .map(|value| date(value, "expectedDate"))
            .transpose()?;
        if let Some(rate) = input.tax_rate_bp {
            domain::rate(rate, "taxRateBp")?;
        }
        let items: HashMap<_, _> = items.iter().map(|item| (item.id.as_str(), item)).collect();
        let lines: Vec<_> = input
            .lines
            .into_iter()
            .map(|line| {
                let item = items.get(line.item_id.as_str()).ok_or_else(|| {
                    PurchasingError::invalid("itemId", "error.purchasing.itemRequired")
                })?;
                let quantity_milli = domain::quantity(line.quantity, &item.uom)?;
                if quantity_milli == 0 {
                    return Err(PurchasingError::invalid(
                        "quantity",
                        "error.inventory.invalidStockQuantity",
                    ));
                }
                domain::rate(line.discount_bp, "discountBp")?;
                Ok(OrderLine {
                    id: Uuid::now_v7().to_string(),
                    item: (*item).clone(),
                    description: text(&line.description, "description", 160, true)?,
                    quantity_milli,
                    unit_price_sen: domain::money(line.unit_price, "unitPrice")?,
                    discount_bp: line.discount_bp,
                    received_milli: 0,
                    billed_milli: 0,
                })
            })
            .collect::<Result<_, _>>()?;
        let amounts = order_amounts(&lines, input.tax_rate_bp)?;
        Ok(Self {
            date: date(&input.date, "date")?.to_string(),
            expected_date: expected_date.map(|value| value.to_string()),
            notes: text(&input.notes, "notes", 500, false)?,
            tax_rate_bp: input.tax_rate_bp,
            total: amounts.total,
            lines,
        })
    }
}

fn order_amounts(lines: &[OrderLine], rate: Option<u32>) -> Result<Amounts, PurchasingError> {
    Amounts::sum(
        lines.iter().map(|line| line.amount(line.quantity_milli)),
        rate,
    )
}

fn order_line_dtos(lines: Vec<OrderLine>) -> Result<Vec<PurchaseOrderLineDto>, PurchasingError> {
    lines
        .into_iter()
        .map(|line| {
            let amount = line.amount(line.quantity_milli)?;
            Ok(PurchaseOrderLineDto {
                id: line.id,
                item: line.item,
                description: line.description,
                quantity: units(line.quantity_milli),
                unit_price: rupiah(line.unit_price_sen),
                discount_bp: line.discount_bp,
                amount: rupiah(amount),
                received: units(line.received_milli),
                billed: units(line.billed_milli),
            })
        })
        .collect()
}

impl OrderLine {
    pub(super) fn amount(&self, qty: i64) -> Result<i64, PurchasingError> {
        domain::line_amount(qty, self.unit_price_sen, self.discount_bp)
    }
}
