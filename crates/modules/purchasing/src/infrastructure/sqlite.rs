//! SQLite storage for document headers. The facade owns transitions.

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ValueRef};
use rusqlite::{Connection, OptionalExtension, Row, ToSql, params, params_from_iter};

use crate::{
    PurchaseKind, PurchasePaymentMethod, PurchaseStatus, PurchaseSummaryDto, PurchasingError,
    SupplierSnapshot, domain,
};

pub(crate) struct Documents<'a>(pub(crate) &'a Connection);

pub(crate) struct Header {
    pub(crate) id: String,
    pub(crate) number: String,
    pub(crate) date: String,
    pub(crate) status: PurchaseStatus,
    pub(crate) supplier: SupplierSnapshot,
    pub(crate) notes: String,
    pub(crate) total_sen: i64,
    pub(crate) paid_sen: i64,
    pub(crate) due_date: Option<String>,
}

impl Header {
    pub(crate) fn summary(&self, kind: PurchaseKind, today: &str) -> PurchaseSummaryDto {
        let payment_status = self
            .due_date
            .as_deref()
            .filter(|_| self.status == PurchaseStatus::Posted)
            .map(|due| domain::payment_status(self.total_sen, self.paid_sen, due, today));
        PurchaseSummaryDto {
            kind,
            id: self.id.clone(),
            number: self.number.clone(),
            status: self.status,
            date: self.date.clone(),
            supplier: self.supplier.clone(),
            total: (kind != PurchaseKind::Receipt).then(|| domain::rupiah(self.total_sen)),
            payment_status,
        }
    }
}

pub(crate) enum NewDetails<'a> {
    Order {
        expected_date: Option<&'a str>,
        tax_rate_bp: Option<u32>,
    },
    Receipt {
        order_id: &'a str,
    },
    Bill {
        order_id: &'a str,
        due_date: &'a str,
    },
    Payment {
        bill_id: &'a str,
        method: PurchasePaymentMethod,
        reference: &'a str,
    },
}

impl NewDetails<'_> {
    pub(crate) fn kind(&self) -> PurchaseKind {
        match self {
            Self::Order { .. } => PurchaseKind::Order,
            Self::Receipt { .. } => PurchaseKind::Receipt,
            Self::Bill { .. } => PurchaseKind::Bill,
            Self::Payment { .. } => PurchaseKind::Payment,
        }
    }
}

impl Documents<'_> {
    pub(crate) fn atomically<T>(
        &self,
        work: impl FnOnce() -> Result<T, PurchasingError>,
    ) -> Result<T, PurchasingError> {
        self.0.execute_batch("SAVEPOINT purchasing_op")?;
        let result = work().and_then(|result| {
            self.0.execute_batch("RELEASE purchasing_op")?;
            Ok(result)
        });
        if result.is_err() {
            let _ = self
                .0
                .execute_batch("ROLLBACK TO purchasing_op; RELEASE purchasing_op");
        }
        result
    }

    pub(crate) fn next_sequence(&self, kind: PurchaseKind, year: i32) -> rusqlite::Result<i64> {
        let table = kind.table();
        self.0.query_row(
            &format!("SELECT COALESCE(MAX(sequence), 0) + 1 FROM {table} WHERE year = ?1"),
            [year],
            |row| row.get(0),
        )
    }

    pub(crate) fn insert(
        &self,
        header: &Header,
        year: i32,
        sequence: i64,
        details: NewDetails<'_>,
    ) -> rusqlite::Result<()> {
        let table = details.kind().table();
        let supplier = &header.supplier;
        let status = header.status.as_sql();
        let method = match details {
            NewDetails::Payment { method, .. } => method.as_sql(),
            _ => "",
        };
        let (columns, placeholders, extra): (_, _, &[&dyn ToSql]) = match &details {
            NewDetails::Order {
                expected_date,
                tax_rate_bp,
            } => (
                "expected_date, tax_rate_bp, total_sen",
                "?14, ?15, ?16",
                &[expected_date, tax_rate_bp, &header.total_sen],
            ),
            NewDetails::Receipt { order_id } => ("order_id", "?14", &[order_id]),
            NewDetails::Bill { order_id, due_date } => (
                "order_id, due_date, invoice_number, total_sen",
                "?14, ?15, '', ?16",
                &[order_id, due_date, &header.total_sen],
            ),
            NewDetails::Payment {
                bill_id, reference, ..
            } => (
                "bill_id, method, reference, total_sen",
                "?14, ?15, ?16, ?17",
                &[bill_id, &method, reference, &header.total_sen],
            ),
        };
        let common: [&dyn ToSql; 13] = [
            &header.id,
            &header.number,
            &year,
            &sequence,
            &status,
            &header.date,
            &supplier.id,
            &supplier.code,
            &supplier.name,
            &supplier.address,
            &supplier.city,
            &supplier.tax_id,
            &supplier.payment_terms_days,
        ];
        self.0.execute(
            &format!(
                "INSERT INTO {table}
                (id, number, year, sequence, status, date, supplier_id, supplier_code,
                 supplier_name, supplier_address, supplier_city, supplier_tax_id,
                 supplier_terms_days, {columns}, notes)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, {placeholders}, ?)"
            ),
            params_from_iter(
                common
                    .into_iter()
                    .chain(extra.iter().copied())
                    .chain([&header.notes as &dyn ToSql]),
            ),
        )?;
        Ok(())
    }

    pub(crate) fn list(
        &self,
        kind: PurchaseKind,
        parent: Option<&str>,
    ) -> rusqlite::Result<Vec<Header>> {
        let parent_column = match kind {
            PurchaseKind::Receipt | PurchaseKind::Bill => "doc.order_id",
            PurchaseKind::Payment => "doc.bill_id",
            PurchaseKind::Order => "NULL",
        };
        let select = header_select(kind, false);
        let mut stmt = self.0.prepare(&format!(
            "{select} WHERE doc.deleted = 0 AND (?1 IS NULL OR {parent_column} = ?1)
             ORDER BY doc.date DESC, doc.year DESC, doc.sequence DESC"
        ))?;
        stmt.query_map([parent], read_header)?.collect()
    }

    pub(crate) fn get(&self, kind: PurchaseKind, id: &str) -> Result<Header, PurchasingError> {
        let select = header_select(kind, false);
        self.0
            .query_row(
                &format!("{select} WHERE doc.id = ?1 AND doc.deleted = 0"),
                [id],
                read_header,
            )
            .optional()?
            .ok_or(PurchasingError::NotFound)
    }

    pub(crate) fn bill_report_headers(
        &self,
        from: Option<&str>,
        to: &str,
    ) -> rusqlite::Result<Vec<Header>> {
        let select = header_select(PurchaseKind::Bill, true);
        let mut stmt = self.0.prepare(&format!(
            "{select} WHERE doc.status = 'posted' AND doc.date <= ?1
             AND (?2 IS NULL OR doc.date >= ?2) ORDER BY doc.date, doc.number"
        ))?;
        stmt.query_map(params![to, from], read_header)?.collect()
    }

    pub(crate) fn update_header(
        &self,
        kind: PurchaseKind,
        header: &Header,
    ) -> rusqlite::Result<()> {
        let table = kind.table();
        let supplier = &header.supplier;
        self.0.execute(
            &format!(
                "UPDATE {table} SET date = ?2, status = ?3, notes = ?4,
                     supplier_id = ?5, supplier_code = ?6, supplier_name = ?7,
                     supplier_address = ?8, supplier_city = ?9, supplier_tax_id = ?10,
                     supplier_terms_days = ?11 WHERE id = ?1"
            ),
            params![
                header.id,
                header.date,
                header.status.as_sql(),
                header.notes,
                supplier.id,
                supplier.code,
                supplier.name,
                supplier.address,
                supplier.city,
                supplier.tax_id,
                supplier.payment_terms_days
            ],
        )?;
        Ok(())
    }

    pub(crate) fn set_status(
        &self,
        kind: PurchaseKind,
        id: &str,
        status: PurchaseStatus,
    ) -> rusqlite::Result<()> {
        let table = kind.table();
        self.0.execute(
            &format!("UPDATE {table} SET status = ?2 WHERE id = ?1"),
            params![id, status.as_sql()],
        )?;
        Ok(())
    }

    pub(crate) fn delete_draft(&self, kind: PurchaseKind, id: &str) -> rusqlite::Result<()> {
        let table = kind.table();
        let private_fields = match kind {
            PurchaseKind::Order => ", expected_date = NULL, tax_rate_bp = NULL, total_sen = 0",
            PurchaseKind::Bill => ", invoice_number = '', total_sen = 0",
            _ => "",
        };
        // Retain the number as a tombstone so the local-year sequence never reuses it.
        self.0.execute(
            &format!(
                "UPDATE {table} SET deleted = 1, supplier_id = '', supplier_code = '',
                supplier_name = '', supplier_address = '', supplier_city = '', supplier_tax_id = '',
                supplier_terms_days = 0, notes = ''{private_fields} WHERE id = ?1"
            ),
            [id],
        )?;
        Ok(())
    }

    /// Draft receipts and bills made from an order.
    pub(crate) fn draft_children(
        &self,
        order_id: &str,
    ) -> rusqlite::Result<Vec<(PurchaseKind, String)>> {
        let mut drafts = Vec::new();
        for kind in [PurchaseKind::Receipt, PurchaseKind::Bill] {
            let table = kind.table();
            let ids = self
                .0
                .prepare(&format!(
                    "SELECT id FROM {table} WHERE order_id = ?1 AND deleted = 0 AND status = ?2"
                ))?
                .query_map(params![order_id, PurchaseStatus::Draft.as_sql()], |row| {
                    row.get::<_, String>(0)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            drafts.extend(ids.into_iter().map(|id| (kind, id)));
        }
        Ok(drafts)
    }

    pub(crate) fn order_fields(&self, id: &str) -> rusqlite::Result<(Option<String>, Option<u32>)> {
        self.0.query_row(
            "SELECT expected_date, tax_rate_bp FROM purchasing_orders WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    }

    pub(crate) fn save_order_fields(
        &self,
        id: &str,
        expected: Option<&str>,
        rate: Option<u32>,
        total: i64,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE purchasing_orders SET expected_date = ?2, tax_rate_bp = ?3, total_sen = ?4 WHERE id = ?1",
            params![id, expected, rate, total],
        )?;
        Ok(())
    }

    pub(crate) fn order_of(&self, kind: PurchaseKind, id: &str) -> rusqlite::Result<String> {
        let table = kind.table();
        self.0.query_row(
            &format!("SELECT order_id FROM {table} WHERE id = ?1"),
            [id],
            |row| row.get(0),
        )
    }

    pub(crate) fn bill_invoice_number(&self, id: &str) -> rusqlite::Result<String> {
        self.0.query_row(
            "SELECT invoice_number FROM purchasing_bills WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
    }

    pub(crate) fn save_bill_fields(
        &self,
        id: &str,
        due_date: &str,
        invoice_number: &str,
        total: i64,
    ) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE purchasing_bills SET due_date = ?2, invoice_number = ?3, total_sen = ?4 WHERE id = ?1",
            params![id, due_date, invoice_number, total],
        )?;
        Ok(())
    }

    pub(crate) fn has_recorded_payments(&self, bill_id: &str) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM purchasing_payments WHERE bill_id = ?1 AND status = 'recorded')",
            [bill_id],
            |row| row.get(0),
        )
    }

    pub(crate) fn payment_fields(
        &self,
        id: &str,
    ) -> rusqlite::Result<(String, PurchasePaymentMethod, String)> {
        self.0.query_row(
            "SELECT bill_id, method, reference FROM purchasing_payments WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
    }

    pub(crate) fn supplier_references(&self, id: &str) -> rusqlite::Result<u32> {
        self.0.query_row(
            "SELECT (
                (SELECT COUNT(*) FROM purchasing_orders WHERE supplier_id = ?1 AND deleted = 0) +
                (SELECT COUNT(*) FROM purchasing_receipts WHERE supplier_id = ?1 AND deleted = 0) +
                (SELECT COUNT(*) FROM purchasing_bills WHERE supplier_id = ?1 AND deleted = 0) +
                (SELECT COUNT(*) FROM purchasing_payments WHERE supplier_id = ?1 AND deleted = 0)
            )",
            [id],
            |row| row.get(0),
        )
    }
}

fn header_select(kind: PurchaseKind, cutoff_paid: bool) -> String {
    let table = kind.table();
    let total = if kind == PurchaseKind::Receipt {
        "0"
    } else {
        "doc.total_sen"
    };
    let cutoff = if cutoff_paid { "AND date <= ?1" } else { "" };
    let (paid, due) = if kind == PurchaseKind::Bill {
        (
            format!(
                "COALESCE((SELECT SUM(total_sen) FROM purchasing_payments
                  WHERE bill_id = doc.id AND status = 'recorded' {cutoff}), 0)"
            ),
            "doc.due_date",
        )
    } else {
        ("0".into(), "NULL")
    };
    format!(
        "SELECT doc.id, doc.number, doc.date, doc.status, doc.supplier_id, doc.supplier_code,
             doc.supplier_name, doc.supplier_address, doc.supplier_city, doc.supplier_tax_id,
             doc.supplier_terms_days, doc.notes, {total}, {paid}, {due} FROM {table} AS doc"
    )
}

fn read_header(row: &Row<'_>) -> rusqlite::Result<Header> {
    Ok(Header {
        id: row.get(0)?,
        number: row.get(1)?,
        date: row.get(2)?,
        status: row.get(3)?,
        supplier: SupplierSnapshot {
            id: row.get(4)?,
            code: row.get(5)?,
            name: row.get(6)?,
            address: row.get(7)?,
            city: row.get(8)?,
            tax_id: row.get(9)?,
            payment_terms_days: row.get(10)?,
        },
        notes: row.get(11)?,
        total_sen: row.get(12)?,
        paid_sen: row.get(13)?,
        due_date: row.get(14)?,
    })
}

impl PurchaseKind {
    pub(crate) const fn table(self) -> &'static str {
        match self {
            Self::Order => "purchasing_orders",
            Self::Receipt => "purchasing_receipts",
            Self::Bill => "purchasing_bills",
            Self::Payment => "purchasing_payments",
        }
    }

    pub(crate) const fn prefix(self) -> &'static str {
        match self {
            Self::Order => "PO",
            Self::Receipt => "GR",
            Self::Bill => "BILL",
            Self::Payment => "PAY",
        }
    }
}

impl PurchaseStatus {
    const fn as_sql(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Sent => "sent",
            Self::Closed => "closed",
            Self::Cancelled => "cancelled",
            Self::Received => "received",
            Self::Posted => "posted",
            Self::Recorded => "recorded",
            Self::Void => "void",
        }
    }
}

impl FromSql for PurchaseStatus {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "draft" => Ok(Self::Draft),
            "sent" => Ok(Self::Sent),
            "closed" => Ok(Self::Closed),
            "cancelled" => Ok(Self::Cancelled),
            "received" => Ok(Self::Received),
            "posted" => Ok(Self::Posted),
            "recorded" => Ok(Self::Recorded),
            "void" => Ok(Self::Void),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

impl PurchasePaymentMethod {
    const fn as_sql(self) -> &'static str {
        match self {
            Self::Cash => "cash",
            Self::Transfer => "transfer",
            Self::Other => "other",
        }
    }
}

impl FromSql for PurchasePaymentMethod {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "cash" => Ok(Self::Cash),
            "transfer" => Ok(Self::Transfer),
            "other" => Ok(Self::Other),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}
