use std::collections::HashMap;

use rusqlite::params;

use super::sqlite::Documents;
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

impl Documents<'_> {
    pub(crate) fn order_lines(&self, id: &str) -> rusqlite::Result<Vec<OrderLine>> {
        let mut stmt = self.0.prepare(
            "SELECT line.id, line.item_id, line.item_code, line.item_name, line.uom, line.description,
                    line.quantity_milli, line.unit_price_sen, line.discount_bp,
                    COALESCE((SELECT SUM(r.quantity_milli) FROM purchasing_receipt_lines AS r
                         JOIN purchasing_receipts AS doc ON doc.id = r.document_id
                         WHERE r.order_line_id = line.id AND doc.status = 'received'), 0),
                    COALESCE((SELECT SUM(b.quantity_milli) FROM purchasing_bill_lines AS b
                         JOIN purchasing_bills AS doc ON doc.id = b.document_id
                         WHERE b.order_line_id = line.id AND doc.status = 'posted'), 0)
             FROM purchasing_order_lines AS line WHERE line.order_id = ?1 ORDER BY line.position",
        )?;
        stmt.query_map([id], |row| {
            Ok(OrderLine {
                id: row.get(0)?,
                item: PurchaseItemSnapshot {
                    id: row.get(1)?,
                    code: row.get(2)?,
                    name: row.get(3)?,
                    uom: row.get(4)?,
                },
                description: row.get(5)?,
                quantity_milli: row.get(6)?,
                unit_price_sen: row.get(7)?,
                discount_bp: row.get(8)?,
                received_milli: row.get(9)?,
                billed_milli: row.get(10)?,
            })
        })?
        .collect()
    }

    pub(crate) fn replace_order_lines(
        &self,
        id: &str,
        lines: &[OrderLine],
    ) -> rusqlite::Result<()> {
        self.clear_lines(PurchaseKind::Order, id)?;
        let mut stmt = self.0.prepare(
            "INSERT INTO purchasing_order_lines (id, order_id, position, item_id, item_code,
              item_name, uom, description, quantity_milli, unit_price_sen, discount_bp)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        for (position, line) in lines.iter().enumerate() {
            stmt.execute(params![
                line.id,
                id,
                position as i64,
                line.item.id,
                line.item.code,
                line.item.name,
                line.item.uom,
                line.description,
                line.quantity_milli,
                line.unit_price_sen,
                line.discount_bp
            ])?;
        }
        Ok(())
    }

    pub(crate) fn quantities(
        &self,
        kind: PurchaseKind,
        id: &str,
    ) -> rusqlite::Result<HashMap<String, i64>> {
        let table = kind.line_table();
        let mut stmt = self.0.prepare(&format!(
            "SELECT order_line_id, quantity_milli FROM {table} WHERE document_id = ?1",
        ))?;
        stmt.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }

    pub(crate) fn replace_quantities(
        &self,
        kind: PurchaseKind,
        id: &str,
        lines: &HashMap<String, i64>,
    ) -> rusqlite::Result<()> {
        self.clear_lines(kind, id)?;
        let table = kind.line_table();
        let mut stmt = self.0.prepare(&format!(
            "INSERT INTO {table} (document_id, order_line_id, quantity_milli) VALUES (?1, ?2, ?3)",
        ))?;
        for (line_id, quantity) in lines.iter().filter(|(_, qty)| **qty > 0) {
            stmt.execute(params![id, line_id, quantity])?;
        }
        Ok(())
    }

    pub(crate) fn clear_lines(&self, kind: PurchaseKind, id: &str) -> rusqlite::Result<()> {
        let table = kind.line_table();
        let column = if kind == PurchaseKind::Order {
            "order_id"
        } else {
            "document_id"
        };
        self.0
            .execute(&format!("DELETE FROM {table} WHERE {column} = ?1"), [id])?;
        Ok(())
    }

    pub(crate) fn item_references(&self, id: &str) -> rusqlite::Result<u32> {
        self.0.query_row(
            "SELECT (
                (SELECT COUNT(DISTINCT order_id) FROM purchasing_order_lines WHERE item_id = ?1) +
                (SELECT COUNT(DISTINCT r.document_id) FROM purchasing_receipt_lines AS r
                 JOIN purchasing_order_lines AS line ON line.id = r.order_line_id WHERE line.item_id = ?1) +
                (SELECT COUNT(DISTINCT b.document_id) FROM purchasing_bill_lines AS b
                 JOIN purchasing_order_lines AS line ON line.id = b.order_line_id WHERE line.item_id = ?1)
            )",
            [id],
            |row| row.get(0),
        )
    }
}

impl PurchaseKind {
    fn line_table(self) -> &'static str {
        match self {
            Self::Order => "purchasing_order_lines",
            Self::Receipt => "purchasing_receipt_lines",
            Self::Bill => "purchasing_bill_lines",
            Self::Payment => unreachable!("Payment Made has no lines"),
        }
    }
}
