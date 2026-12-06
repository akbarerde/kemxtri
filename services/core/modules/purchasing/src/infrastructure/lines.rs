use std::collections::HashMap;

use super::postgres::{Documents, Stored};
use crate::{PurchaseItemSnapshot, PurchaseKind};

pub(crate) struct OrderLine {
    pub(crate) id: String,
    pub(crate) item: PurchaseItemSnapshot,
    pub(crate) description: String,
    pub(crate) quantity_milli: i64,
    pub(crate) unit_price_sen: i64,
    pub(crate) discount_bp: u32,
    pub(crate) received_milli: i64,
    pub(crate) billed_milli: i64,
}

impl Documents<'_, '_> {
    pub(crate) fn order_lines(&self, id: &str) -> Stored<Vec<OrderLine>> {
        self.tx
            .query(
                "SELECT line.id, line.item_id, line.item_code, line.item_name, line.uom, line.description,
                    line.quantity_milli, line.unit_price_sen, line.discount_bp,
                    COALESCE((SELECT SUM(r.quantity_milli) FROM purchasing.receipt_lines AS r
                         JOIN purchasing.receipts AS doc ON doc.id = r.document_id
                         WHERE r.order_line_id = line.id AND doc.status = 'received'), 0)::BIGINT,
                    COALESCE((SELECT SUM(b.quantity_milli) FROM purchasing.bill_lines AS b
                         JOIN purchasing.bills AS doc ON doc.id = b.document_id
                         WHERE b.order_line_id = line.id AND doc.status = 'posted'), 0)::BIGINT
             FROM purchasing.order_lines AS line WHERE line.order_id = $1 ORDER BY line.position",
                &[&id],
            )?
            .iter()
            .map(|row| {
                Ok(OrderLine {
                    id: row.try_get(0)?,
                    item: PurchaseItemSnapshot {
                        id: row.try_get(1)?,
                        code: row.try_get(2)?,
                        name: row.try_get(3)?,
                        uom: row.try_get(4)?,
                    },
                    description: row.try_get(5)?,
                    quantity_milli: row.try_get(6)?,
                    unit_price_sen: row.try_get(7)?,
                    discount_bp: row.try_get::<_, i64>(8)? as u32,
                    received_milli: row.try_get(9)?,
                    billed_milli: row.try_get(10)?,
                })
            })
            .collect()
    }

    pub(crate) fn replace_order_lines(&self, id: &str, lines: &[OrderLine]) -> Stored<()> {
        self.clear_lines(PurchaseKind::Order, id)?;
        for (position, line) in lines.iter().enumerate() {
            self.tx.execute(
                "INSERT INTO purchasing.order_lines (id, order_id, position, item_id, item_code,
                  item_name, uom, description, quantity_milli, unit_price_sen, discount_bp,
                  changed_by, changed_at_ms)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
                &[
                    &line.id,
                    &id,
                    &(position as i64),
                    &line.item.id,
                    &line.item.code,
                    &line.item.name,
                    &line.item.uom,
                    &line.description,
                    &line.quantity_milli,
                    &line.unit_price_sen,
                    &i64::from(line.discount_bp),
                    &self.audit.user_id,
                    &self.audit.at_ms,
                ],
            )?;
        }
        Ok(())
    }

    pub(crate) fn quantities(&self, kind: PurchaseKind, id: &str) -> Stored<HashMap<String, i64>> {
        let table = kind.line_table();
        self.tx
            .query(
                &format!(
                    "SELECT order_line_id, quantity_milli FROM {table} WHERE document_id = $1"
                ),
                &[&id],
            )?
            .iter()
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
            .collect()
    }

    pub(crate) fn replace_quantities(
        &self,
        kind: PurchaseKind,
        id: &str,
        lines: &HashMap<String, i64>,
    ) -> Stored<()> {
        self.clear_lines(kind, id)?;
        let table = kind.line_table();
        for (line_id, quantity) in lines.iter().filter(|(_, qty)| **qty > 0) {
            self.tx.execute(
                &format!(
                    "INSERT INTO {table} (document_id, order_line_id, quantity_milli,
                        changed_by, changed_at_ms) VALUES ($1, $2, $3, $4, $5)"
                ),
                &[
                    &id,
                    line_id,
                    quantity,
                    &self.audit.user_id,
                    &self.audit.at_ms,
                ],
            )?;
        }
        Ok(())
    }

    pub(crate) fn clear_lines(&self, kind: PurchaseKind, id: &str) -> Stored<()> {
        let table = kind.line_table();
        let column = if kind == PurchaseKind::Order {
            "order_id"
        } else {
            "document_id"
        };
        self.tx
            .execute(&format!("DELETE FROM {table} WHERE {column} = $1"), &[&id])?;
        Ok(())
    }

    pub(crate) fn item_references(&self, id: &str) -> Stored<u32> {
        let count: i64 = self
            .tx
            .query_one(
                "SELECT (
                (SELECT COUNT(DISTINCT order_id) FROM purchasing.order_lines WHERE item_id = $1) +
                (SELECT COUNT(DISTINCT r.document_id) FROM purchasing.receipt_lines AS r
                 JOIN purchasing.order_lines AS line ON line.id = r.order_line_id WHERE line.item_id = $1) +
                (SELECT COUNT(DISTINCT b.document_id) FROM purchasing.bill_lines AS b
                 JOIN purchasing.order_lines AS line ON line.id = b.order_line_id WHERE line.item_id = $1)
            )",
                &[&id],
            )?
            .try_get(0)?;
        Ok(count as u32)
    }
}

impl PurchaseKind {
    fn line_table(self) -> &'static str {
        match self {
            Self::Order => "purchasing.order_lines",
            Self::Receipt => "purchasing.receipt_lines",
            Self::Bill => "purchasing.bill_lines",
            Self::Payment => unreachable!("Payment Made has no lines"),
        }
    }
}
