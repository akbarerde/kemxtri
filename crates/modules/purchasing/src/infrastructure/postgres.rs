//! PostgreSQL storage for document headers. The facade owns transitions.
//!
//! Money and quantities are `BIGINT`; sums are cast back to `BIGINT`. Text is
//! ordered as bytes (`COLLATE "C"`), as in SQLite. Changes lock the document
//! (or its order) first and read in a new statement, so progress totals read
//! by subquery never come from before a concurrent commit.

use ::postgres::{Row, types::ToSql};
use kemxtri_postgres::{Audit, Tx};

use crate::{
    PurchaseKind, PurchasePaymentMethod, PurchaseStatus, PurchaseSummaryDto, PurchasingError,
    SupplierSnapshot, domain,
};

/// Why a storage call failed.
#[derive(Debug)]
pub(crate) enum StoreError {
    Postgres(::postgres::Error),
    /// A stored value no longer passes its rules.
    Corrupt(String),
}

impl From<::postgres::Error> for StoreError {
    fn from(error: ::postgres::Error) -> Self {
        Self::Postgres(error)
    }
}

pub(crate) type Stored<T> = Result<T, StoreError>;

pub(crate) struct Documents<'a, 'b> {
    pub(crate) tx: &'a Tx<'b>,
    pub(crate) audit: &'a Audit,
}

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
    pub(crate) version: i64,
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

impl Documents<'_, '_> {
    pub(crate) fn atomically<T>(
        &self,
        work: impl FnOnce() -> Result<T, PurchasingError>,
    ) -> Result<T, PurchasingError> {
        self.tx.atomically("purchasing_op", work)
    }

    /// The next sequence of `kind` in `year`. A transaction-scoped lock is
    /// taken first, so two documents of a series never share a number; the
    /// highest number includes drafts that were deleted (kept as tombstones).
    pub(crate) fn next_sequence(&self, kind: PurchaseKind, year: i32) -> Stored<i64> {
        let table = kind.table();
        self.tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtext($1))",
            &[&format!("{table}.{year}")],
        )?;
        Ok(self
            .tx
            .query_one(
                &format!("SELECT COALESCE(MAX(sequence), 0) + 1 FROM {table} WHERE year = $1"),
                &[&i64::from(year)],
            )?
            .try_get(0)?)
    }

    pub(crate) fn insert(
        &self,
        header: &Header,
        year: i32,
        sequence: i64,
        details: NewDetails<'_>,
    ) -> Stored<()> {
        let table = details.kind().table();
        let supplier = &header.supplier;
        let status = header.status.as_sql();
        let method = match details {
            NewDetails::Payment { method, .. } => method.as_sql(),
            _ => "",
        };
        let year = i64::from(year);
        let terms = i64::from(supplier.payment_terms_days);
        let tax_rate = match &details {
            NewDetails::Order { tax_rate_bp, .. } => tax_rate_bp.map(i64::from),
            _ => None,
        };
        let mut columns = vec![
            "id",
            "number",
            "year",
            "sequence",
            "status",
            "date",
            "supplier_id",
            "supplier_code",
            "supplier_name",
            "supplier_address",
            "supplier_city",
            "supplier_tax_id",
            "supplier_terms_days",
            "notes",
        ];
        let mut values: Vec<&(dyn ToSql + Sync)> = vec![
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
            &terms,
            &header.notes,
        ];
        match &details {
            NewDetails::Order { expected_date, .. } => {
                columns.extend(["expected_date", "tax_rate_bp", "total_sen"]);
                values.extend([
                    expected_date as &(dyn ToSql + Sync),
                    &tax_rate,
                    &header.total_sen,
                ]);
            }
            NewDetails::Receipt { order_id } => {
                columns.push("order_id");
                values.push(order_id);
            }
            NewDetails::Bill { order_id, due_date } => {
                columns.extend(["order_id", "due_date", "invoice_number", "total_sen"]);
                values.extend([
                    order_id as &(dyn ToSql + Sync),
                    due_date,
                    &"",
                    &header.total_sen,
                ]);
            }
            NewDetails::Payment {
                bill_id, reference, ..
            } => {
                columns.extend(["bill_id", "method", "reference", "total_sen"]);
                values.extend([
                    bill_id as &(dyn ToSql + Sync),
                    &method,
                    reference,
                    &header.total_sen,
                ]);
            }
        }
        columns.extend(["changed_by", "changed_at_ms"]);
        values.extend([
            &self.audit.user_id as &(dyn ToSql + Sync),
            &self.audit.at_ms,
        ]);
        let placeholders: Vec<String> = (1..=values.len()).map(|n| format!("${n}")).collect();
        self.tx.execute(
            &format!(
                "INSERT INTO {table} ({}) VALUES ({})",
                columns.join(", "),
                placeholders.join(", ")
            ),
            &values,
        )?;
        Ok(())
    }

    pub(crate) fn list(&self, kind: PurchaseKind, parent: Option<&str>) -> Stored<Vec<Header>> {
        let parent_column = match kind {
            PurchaseKind::Receipt | PurchaseKind::Bill => "doc.order_id",
            PurchaseKind::Payment => "doc.bill_id",
            PurchaseKind::Order => "NULL::TEXT",
        };
        let select = header_select(kind, false);
        self.tx
            .query(
                &format!(
                    "{select} WHERE NOT doc.deleted AND ($1::TEXT IS NULL OR {parent_column} = $1::TEXT)
                     ORDER BY doc.date COLLATE \"C\" DESC, doc.year DESC, doc.sequence DESC"
                ),
                &[&parent],
            )?
            .iter()
            .map(read_header)
            .collect()
    }

    pub(crate) fn get(&self, kind: PurchaseKind, id: &str) -> Result<Header, PurchasingError> {
        let select = header_select(kind, false);
        self.tx
            .query_opt(
                &format!("{select} WHERE doc.id = $1 AND NOT doc.deleted"),
                &[&id],
            )
            .map_err(StoreError::from)?
            .as_ref()
            .map(read_header)
            .transpose()?
            .ok_or(PurchasingError::NotFound)
    }

    /// Locks the document's row until the transaction ends.
    pub(crate) fn lock(&self, kind: PurchaseKind, id: &str) -> Stored<()> {
        self.tx.query_opt(
            &format!("SELECT 1 FROM {} WHERE id = $1 FOR UPDATE", kind.table()),
            &[&id],
        )?;
        Ok(())
    }

    /// Locks the document, then reads it in a new statement.
    pub(crate) fn get_locked(
        &self,
        kind: PurchaseKind,
        id: &str,
    ) -> Result<Header, PurchasingError> {
        self.lock(kind, id)?;
        self.get(kind, id)
    }

    pub(crate) fn bill_report_headers(&self, from: Option<&str>, to: &str) -> Stored<Vec<Header>> {
        let select = header_select(PurchaseKind::Bill, true);
        self.tx
            .query(
                &format!(
                    "{select} WHERE doc.status = 'posted' AND doc.date <= $1::TEXT
                     AND ($2::TEXT IS NULL OR doc.date >= $2::TEXT)
                     ORDER BY doc.date COLLATE \"C\", doc.number COLLATE \"C\""
                ),
                &[&to, &from],
            )?
            .iter()
            .map(read_header)
            .collect()
    }

    /// Saves the header. `false` when its version is no longer `expected`
    /// (the caller found the row).
    pub(crate) fn update_header(
        &self,
        kind: PurchaseKind,
        header: &Header,
        expected: Option<i64>,
    ) -> Stored<bool> {
        let table = kind.table();
        let supplier = &header.supplier;
        let terms = i64::from(supplier.payment_terms_days);
        let rows = self.tx.execute(
            &format!(
                "UPDATE {table} SET date = $2, status = $3, notes = $4,
                     supplier_id = $5, supplier_code = $6, supplier_name = $7,
                     supplier_address = $8, supplier_city = $9, supplier_tax_id = $10,
                     supplier_terms_days = $11, version = version + 1,
                     changed_by = $12, changed_at_ms = $13
                 WHERE id = $1 AND ($14::BIGINT IS NULL OR version = $14)"
            ),
            &[
                &header.id,
                &header.date,
                &header.status.as_sql(),
                &header.notes,
                &supplier.id,
                &supplier.code,
                &supplier.name,
                &supplier.address,
                &supplier.city,
                &supplier.tax_id,
                &terms,
                &self.audit.user_id,
                &self.audit.at_ms,
                &expected,
            ],
        )?;
        Ok(rows > 0)
    }

    pub(crate) fn set_status(
        &self,
        kind: PurchaseKind,
        id: &str,
        status: PurchaseStatus,
    ) -> Stored<()> {
        let table = kind.table();
        self.tx.execute(
            &format!(
                "UPDATE {table} SET status = $2, version = version + 1,
                     changed_by = $3, changed_at_ms = $4 WHERE id = $1"
            ),
            &[
                &id,
                &status.as_sql(),
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete_draft(&self, kind: PurchaseKind, id: &str) -> Stored<()> {
        let table = kind.table();
        let private_fields = match kind {
            PurchaseKind::Order => ", expected_date = NULL, tax_rate_bp = NULL, total_sen = 0",
            PurchaseKind::Bill => ", invoice_number = '', total_sen = 0",
            _ => "",
        };
        // Retain the number as a tombstone so the local-year sequence never reuses it.
        self.tx.execute(
            &format!(
                "UPDATE {table} SET deleted = TRUE, supplier_id = '', supplier_code = '',
                supplier_name = '', supplier_address = '', supplier_city = '', supplier_tax_id = '',
                supplier_terms_days = 0, notes = ''{private_fields},
                version = version + 1, changed_by = $2, changed_at_ms = $3 WHERE id = $1"
            ),
            &[&id, &self.audit.user_id, &self.audit.at_ms],
        )?;
        Ok(())
    }

    /// Draft receipts and bills made from an order.
    pub(crate) fn draft_children(&self, order_id: &str) -> Stored<Vec<(PurchaseKind, String)>> {
        let mut drafts = Vec::new();
        for kind in [PurchaseKind::Receipt, PurchaseKind::Bill] {
            let table = kind.table();
            for row in self.tx.query(
                &format!(
                    "SELECT id FROM {table} WHERE order_id = $1 AND NOT deleted AND status = $2
                     ORDER BY id COLLATE \"C\""
                ),
                &[&order_id, &PurchaseStatus::Draft.as_sql()],
            )? {
                drafts.push((kind, row.try_get::<_, String>(0)?));
            }
        }
        Ok(drafts)
    }

    pub(crate) fn order_fields(&self, id: &str) -> Stored<(Option<String>, Option<u32>)> {
        let row = self.tx.query_one(
            "SELECT expected_date, tax_rate_bp FROM purchasing.orders WHERE id = $1",
            &[&id],
        )?;
        Ok((
            row.try_get(0)?,
            row.try_get::<_, Option<i64>>(1)?.map(|rate| rate as u32),
        ))
    }

    pub(crate) fn save_order_fields(
        &self,
        id: &str,
        expected: Option<&str>,
        rate: Option<u32>,
        total: i64,
    ) -> Stored<()> {
        self.tx.execute(
            "UPDATE purchasing.orders SET expected_date = $2, tax_rate_bp = $3, total_sen = $4
             WHERE id = $1",
            &[&id, &expected, &rate.map(i64::from), &total],
        )?;
        Ok(())
    }

    pub(crate) fn order_of(&self, kind: PurchaseKind, id: &str) -> Stored<String> {
        let table = kind.table();
        Ok(self
            .tx
            .query_one(
                &format!("SELECT order_id FROM {table} WHERE id = $1"),
                &[&id],
            )?
            .try_get(0)?)
    }

    pub(crate) fn bill_invoice_number(&self, id: &str) -> Stored<String> {
        Ok(self
            .tx
            .query_one(
                "SELECT invoice_number FROM purchasing.bills WHERE id = $1",
                &[&id],
            )?
            .try_get(0)?)
    }

    pub(crate) fn save_bill_fields(
        &self,
        id: &str,
        due_date: &str,
        invoice_number: &str,
        total: i64,
    ) -> Stored<()> {
        self.tx.execute(
            "UPDATE purchasing.bills SET due_date = $2, invoice_number = $3, total_sen = $4
             WHERE id = $1",
            &[&id, &due_date, &invoice_number, &total],
        )?;
        Ok(())
    }

    pub(crate) fn has_recorded_payments(&self, bill_id: &str) -> Stored<bool> {
        Ok(self
            .tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM purchasing.payments
                 WHERE bill_id = $1 AND status = 'recorded')",
                &[&bill_id],
            )?
            .try_get(0)?)
    }

    pub(crate) fn payment_fields(
        &self,
        id: &str,
    ) -> Stored<(String, PurchasePaymentMethod, String)> {
        let row = self.tx.query_one(
            "SELECT bill_id, method, reference FROM purchasing.payments WHERE id = $1",
            &[&id],
        )?;
        let method: String = row.try_get(1)?;
        Ok((
            row.try_get(0)?,
            PurchasePaymentMethod::from_sql(&method)
                .ok_or_else(|| StoreError::Corrupt(format!("payment method {method}")))?,
            row.try_get(2)?,
        ))
    }

    pub(crate) fn supplier_references(&self, id: &str) -> Stored<u32> {
        let count: i64 = self
            .tx
            .query_one(
                "SELECT (
                (SELECT COUNT(*) FROM purchasing.orders WHERE supplier_id = $1 AND NOT deleted) +
                (SELECT COUNT(*) FROM purchasing.receipts WHERE supplier_id = $1 AND NOT deleted) +
                (SELECT COUNT(*) FROM purchasing.bills WHERE supplier_id = $1 AND NOT deleted) +
                (SELECT COUNT(*) FROM purchasing.payments WHERE supplier_id = $1 AND NOT deleted)
            )",
                &[&id],
            )?
            .try_get(0)?;
        Ok(count as u32)
    }
}

fn header_select(kind: PurchaseKind, cutoff_paid: bool) -> String {
    let table = kind.table();
    let total = if kind == PurchaseKind::Receipt {
        "0::BIGINT"
    } else {
        "doc.total_sen"
    };
    let cutoff = if cutoff_paid {
        "AND date <= $1::TEXT"
    } else {
        ""
    };
    let (paid, due) = if kind == PurchaseKind::Bill {
        (
            format!(
                "COALESCE((SELECT SUM(total_sen) FROM purchasing.payments
                  WHERE bill_id = doc.id AND status = 'recorded' {cutoff}), 0)::BIGINT"
            ),
            "doc.due_date",
        )
    } else {
        ("0::BIGINT".into(), "NULL::TEXT")
    };
    format!(
        "SELECT doc.id, doc.number, doc.date, doc.status, doc.supplier_id, doc.supplier_code,
             doc.supplier_name, doc.supplier_address, doc.supplier_city, doc.supplier_tax_id,
             doc.supplier_terms_days, doc.notes, {total}, {paid}, {due}, doc.version
             FROM {table} AS doc"
    )
}

fn read_header(row: &Row) -> Stored<Header> {
    let status: String = row.try_get(3)?;
    Ok(Header {
        id: row.try_get(0)?,
        number: row.try_get(1)?,
        date: row.try_get(2)?,
        status: PurchaseStatus::from_sql(&status)
            .ok_or_else(|| StoreError::Corrupt(format!("purchase status {status}")))?,
        supplier: SupplierSnapshot {
            id: row.try_get(4)?,
            code: row.try_get(5)?,
            name: row.try_get(6)?,
            address: row.try_get(7)?,
            city: row.try_get(8)?,
            tax_id: row.try_get(9)?,
            payment_terms_days: row.try_get::<_, i64>(10)? as u32,
        },
        notes: row.try_get(11)?,
        total_sen: row.try_get(12)?,
        paid_sen: row.try_get(13)?,
        due_date: row.try_get(14)?,
        version: row.try_get(15)?,
    })
}

impl PurchaseKind {
    pub(crate) const fn table(self) -> &'static str {
        match self {
            Self::Order => "purchasing.orders",
            Self::Receipt => "purchasing.receipts",
            Self::Bill => "purchasing.bills",
            Self::Payment => "purchasing.payments",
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
    pub(crate) const fn as_sql(self) -> &'static str {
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

    fn from_sql(key: &str) -> Option<Self> {
        Some(match key {
            "draft" => Self::Draft,
            "sent" => Self::Sent,
            "closed" => Self::Closed,
            "cancelled" => Self::Cancelled,
            "received" => Self::Received,
            "posted" => Self::Posted,
            "recorded" => Self::Recorded,
            "void" => Self::Void,
            _ => return None,
        })
    }
}

impl PurchasePaymentMethod {
    pub(crate) const fn as_sql(self) -> &'static str {
        match self {
            Self::Cash => "cash",
            Self::Transfer => "transfer",
            Self::Other => "other",
        }
    }

    fn from_sql(key: &str) -> Option<Self> {
        Some(match key {
            "cash" => Self::Cash,
            "transfer" => Self::Transfer,
            "other" => Self::Other,
            _ => return None,
        })
    }
}
