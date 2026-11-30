//! PostgreSQL rows and queries owned by Sales.
//!
//! Money and quantities are `BIGINT`; sums are cast back to `BIGINT` (a sum of
//! `BIGINT` is `NUMERIC`). Text is ordered as bytes (`COLLATE "C"`), as in
//! SQLite. Writes lock the document row first and read it in a new
//! statement, so totals read by subquery (`paid`) are never from before a
//! concurrent commit.

use ::postgres::{Row, types::ToSql};
use kemxtri_postgres::{Audit, Tx};

use crate::{
    CustomerSnapshot, InvoiceReportRow, PaymentMethod, ProjectSnapshot, SalesCompany, SalesKind,
    SalesLinkDto, SalesStatus, WristbandSnapshot,
    domain::{Amounts, next_number},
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

type Stored<T> = Result<T, StoreError>;

pub(crate) struct PgSales<'a, 'b> {
    pub(crate) tx: &'a Tx<'b>,
    pub(crate) audit: &'a Audit,
}

pub(crate) struct Header {
    pub id: String,
    pub number: String,
    pub status: SalesStatus,
    pub date: String,
    pub customer: CustomerSnapshot,
    pub tax_rate_bp: Option<u32>,
    pub notes: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
    pub source_id: Option<String>,
    pub project: Option<ProjectSnapshot>,
    pub valid_until: Option<String>,
    pub due_date: Option<String>,
    pub amounts: Amounts,
    pub paid_sen: i64,
    pub method: Option<PaymentMethod>,
    pub reference: String,
    pub version: i64,
}

#[derive(Clone)]
pub(crate) struct Line {
    pub id: String,
    pub description: String,
    pub quantity: u32,
    pub price_sen: i64,
    pub discount_bp: u32,
    pub amount_sen: i64,
    pub wristband: Option<WristbandSnapshot>,
    pub order_line_id: Option<String>,
}

impl SalesKind {
    const fn table(self) -> &'static str {
        match self {
            Self::Quotation => "sales.quotations",
            Self::Order => "sales.orders",
            Self::Delivery => "sales.deliveries",
            Self::Invoice => "sales.invoices",
            Self::Payment => "sales.payments",
        }
    }

    const fn line_table(self) -> Option<&'static str> {
        match self {
            Self::Quotation => Some("sales.quotation_lines"),
            Self::Order => Some("sales.order_lines"),
            Self::Delivery => Some("sales.delivery_lines"),
            Self::Invoice => Some("sales.invoice_lines"),
            Self::Payment => None,
        }
    }

    const fn prefix(self) -> &'static str {
        match self {
            Self::Quotation => "QUO",
            Self::Order => "SO",
            Self::Delivery => "DO",
            Self::Invoice => "INV",
            Self::Payment => "RCV",
        }
    }

    const fn source_column(self) -> Option<&'static str> {
        match self {
            Self::Quotation => None,
            Self::Order => Some("quotation_id"),
            Self::Delivery | Self::Invoice => Some("order_id"),
            Self::Payment => Some("invoice_id"),
        }
    }

    fn select(self) -> String {
        let (project_id, project_name) = if self == Self::Order {
            ("project_id", "project_name")
        } else {
            ("NULL::TEXT", "NULL::TEXT")
        };
        let valid_until = if self == Self::Quotation {
            "valid_until"
        } else {
            "NULL::TEXT"
        };
        let due_date = if self == Self::Invoice {
            "due_date"
        } else {
            "NULL::TEXT"
        };
        let paid = if self == Self::Invoice {
            "COALESCE((SELECT SUM(p.amount_sen) FROM sales.payments p
             WHERE p.invoice_id = doc.id AND p.status = 'recorded'), 0)::BIGINT"
        } else {
            "0::BIGINT"
        };
        let amounts = if self == Self::Payment {
            "0::BIGINT, 0::BIGINT, amount_sen, method, reference"
        } else {
            "subtotal_sen, tax_sen, total_sen, NULL::TEXT, ''::TEXT"
        };
        format!(
            "SELECT id, number, status, date, customer_id, customer_code, customer_name,
                    customer_address, customer_city, customer_tax_id, tax_rate_bp, notes,
                    created_at_ms, updated_at_ms, {}, {project_id}, {project_name},
                    {valid_until}, {due_date}, {amounts}, {paid}, version
             FROM {} AS doc",
            self.source_column()
                .map_or_else(|| "NULL::TEXT".to_owned(), str::to_owned),
            self.table(),
        )
    }
}

impl<'a, 'b> PgSales<'a, 'b> {
    pub(crate) fn invoice_report_rows(
        &self,
        from: Option<&str>,
        to: &str,
        as_of: &str,
    ) -> Stored<Vec<InvoiceReportRow>> {
        self.tx
            .query(
                "SELECT i.id, i.number, i.date, i.due_date, i.customer_id, i.customer_code,
                    i.customer_name, o.project_id, o.project_name, i.subtotal_sen, i.tax_sen,
                    i.total_sen,
                    COALESCE((SELECT SUM(p.amount_sen) FROM sales.payments p
                              WHERE p.invoice_id = i.id AND p.status = 'recorded'
                                AND p.date <= $3), 0)::BIGINT
                 FROM sales.invoices i JOIN sales.orders o ON o.id = i.order_id
                 WHERE i.status = 'issued' AND ($1::TEXT IS NULL OR i.date >= $1::TEXT)
                   AND i.date <= $2
                 ORDER BY i.date COLLATE \"C\", i.number COLLATE \"C\"",
                &[&from, &to, &as_of],
            )?
            .iter()
            .map(|row| {
                let project = match row.try_get::<_, Option<String>>(7)? {
                    Some(id) => Some(ProjectSnapshot {
                        id,
                        name: row.try_get(8)?,
                    }),
                    None => None,
                };
                Ok(InvoiceReportRow {
                    id: row.try_get(0)?,
                    number: row.try_get(1)?,
                    date: row.try_get(2)?,
                    due_date: row.try_get(3)?,
                    customer_id: row.try_get(4)?,
                    customer_code: row.try_get(5)?,
                    customer_name: row.try_get(6)?,
                    project,
                    subtotal_sen: row.try_get(9)?,
                    tax_sen: row.try_get(10)?,
                    total_sen: row.try_get(11)?,
                    paid_sen: row.try_get(12)?,
                    status: SalesStatus::Issued,
                })
            })
            .collect()
    }

    pub(crate) fn atomically<T, E: From<::postgres::Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.tx.atomically("sales_op", f)
    }

    /// Takes the next number of `kind`'s series for `year`. The row is
    /// updated (or created), so a concurrent document of the series waits for
    /// this transaction and gets the next number.
    pub(crate) fn assign_number(&self, kind: SalesKind, year: i32) -> Stored<String> {
        let prefix = kind.prefix();
        let existing: i64 = self
            .tx
            .query_one(
                "INSERT INTO sales.number_sequences (prefix, year, sequence, changed_by, changed_at_ms)
                 VALUES ($1, $2, 1, $3, $4)
                 ON CONFLICT (prefix, year) DO UPDATE
                 SET sequence = number_sequences.sequence + 1,
                     changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms
                 RETURNING sequence - 1",
                &[
                    &prefix,
                    &i64::from(year),
                    &self.audit.user_id,
                    &self.audit.at_ms,
                ],
            )?
            .try_get(0)?;
        Ok(next_number(prefix, year, existing))
    }

    pub(crate) fn list(&self, kind: SalesKind) -> Stored<Vec<Header>> {
        self.tx
            .query(
                &format!(
                    "{} ORDER BY created_at_ms DESC, id COLLATE \"C\" DESC",
                    kind.select(),
                ),
                &[],
            )?
            .iter()
            .map(read_header)
            .collect()
    }

    pub(crate) fn find(&self, kind: SalesKind, id: &str) -> Stored<Option<Header>> {
        self.tx
            .query_opt(&format!("{} WHERE id = $1", kind.select()), &[&id])?
            .as_ref()
            .map(read_header)
            .transpose()
    }

    /// Locks the document's row, then reads it in a new statement.
    pub(crate) fn find_locked(&self, kind: SalesKind, id: &str) -> Stored<Option<Header>> {
        self.lock(kind, id)?;
        self.find(kind, id)
    }

    /// Locks the document's row until the transaction ends.
    pub(crate) fn lock(&self, kind: SalesKind, id: &str) -> Stored<()> {
        self.tx.query_opt(
            &format!("SELECT 1 FROM {} WHERE id = $1 FOR UPDATE", kind.table()),
            &[&id],
        )?;
        Ok(())
    }

    pub(crate) fn insert(&self, kind: SalesKind, doc: &Header) -> Stored<()> {
        let mut columns = vec![
            "id",
            "number",
            "status",
            "date",
            "customer_id",
            "customer_code",
            "customer_name",
            "customer_address",
            "customer_city",
            "customer_tax_id",
            "tax_rate_bp",
            "notes",
            "created_at_ms",
            "updated_at_ms",
        ];
        let customer = &doc.customer;
        let status = doc.status.key();
        let method = doc.method.map(PaymentMethod::key);
        let project_id = doc.project.as_ref().map(|p| p.id.as_str());
        let project_name = doc.project.as_ref().map(|p| p.name.as_str());
        let tax_rate_bp = doc.tax_rate_bp.map(i64::from);
        let mut values: Vec<&(dyn ToSql + Sync)> = vec![
            &doc.id,
            &doc.number,
            &status,
            &doc.date,
            &customer.id,
            &customer.code,
            &customer.name,
            &customer.address,
            &customer.city,
            &customer.tax_id,
            &tax_rate_bp,
            &doc.notes,
            &doc.created_at_ms,
            &doc.updated_at_ms,
        ];

        if let Some(column) = kind.source_column() {
            columns.push(column);
            values.push(&doc.source_id);
        }
        match kind {
            SalesKind::Quotation => {
                columns.push("valid_until");
                values.push(&doc.valid_until);
            }
            SalesKind::Order => {
                columns.extend(["project_id", "project_name"]);
                values.extend([&project_id as &(dyn ToSql + Sync), &project_name]);
            }
            SalesKind::Delivery => {}
            SalesKind::Invoice => {
                columns.push("due_date");
                values.push(&doc.due_date);
            }
            SalesKind::Payment => {
                columns.extend(["amount_sen", "method", "reference"]);
                values.extend([
                    &doc.amounts.total as &(dyn ToSql + Sync),
                    &method,
                    &doc.reference,
                ]);
            }
        }
        if kind != SalesKind::Payment {
            columns.extend(["subtotal_sen", "tax_sen", "total_sen"]);
            values.extend([
                &doc.amounts.subtotal as &(dyn ToSql + Sync),
                &doc.amounts.tax,
                &doc.amounts.total,
            ]);
        }
        columns.extend(["changed_by", "changed_at_ms"]);
        values.extend([
            &self.audit.user_id as &(dyn ToSql + Sync),
            &self.audit.at_ms,
        ]);
        let placeholders: Vec<String> = (1..=values.len()).map(|n| format!("${n}")).collect();
        self.tx.execute(
            &format!(
                "INSERT INTO {} ({}) VALUES ({})",
                kind.table(),
                columns.join(", "),
                placeholders.join(", ")
            ),
            &values,
        )?;
        Ok(())
    }

    /// Saves a draft's header. `false` when its version is no longer
    /// `expected` (the row exists: the caller found it).
    pub(crate) fn save_draft(
        &self,
        kind: SalesKind,
        doc: &Header,
        expected: Option<i64>,
    ) -> Stored<bool> {
        let customer = &doc.customer;
        let tax_rate_bp = doc.tax_rate_bp.map(i64::from);
        let mut values: Vec<&(dyn ToSql + Sync)> = vec![
            &doc.id,
            &doc.date,
            &customer.id,
            &customer.code,
            &customer.name,
            &customer.address,
            &customer.city,
            &customer.tax_id,
            &tax_rate_bp,
            &doc.notes,
            &doc.updated_at_ms,
            &doc.amounts.subtotal,
            &doc.amounts.tax,
            &doc.amounts.total,
        ];
        let project_id = doc.project.as_ref().map(|p| p.id.as_str());
        let project_name = doc.project.as_ref().map(|p| p.name.as_str());
        let (extra, next) = match kind {
            SalesKind::Quotation => {
                values.push(&doc.valid_until);
                (", valid_until = $15".to_owned(), 16)
            }
            SalesKind::Order => {
                values.extend([&project_id as &(dyn ToSql + Sync), &project_name]);
                (", project_id = $15, project_name = $16".to_owned(), 17)
            }
            SalesKind::Invoice => {
                values.push(&doc.due_date);
                (", due_date = $15".to_owned(), 16)
            }
            SalesKind::Delivery => (String::new(), 15),
            SalesKind::Payment => unreachable!("payments have no draft"),
        };
        values.extend([
            &self.audit.user_id as &(dyn ToSql + Sync),
            &self.audit.at_ms,
            &expected,
        ]);
        let changed = format!(
            ", version = version + 1, changed_by = ${}, changed_at_ms = ${}",
            next,
            next + 1
        );
        let rows = self.tx.execute(
            &format!(
                "UPDATE {} SET date = $2, customer_id = $3, customer_code = $4, customer_name = $5,
                    customer_address = $6, customer_city = $7, customer_tax_id = $8, tax_rate_bp = $9,
                    notes = $10, updated_at_ms = $11, subtotal_sen = $12, tax_sen = $13, total_sen = $14
                    {extra}{changed} WHERE id = $1 AND (${exp}::BIGINT IS NULL OR version = ${exp})",
                kind.table(),
                exp = next + 2,
            ),
            &values,
        )?;
        Ok(rows > 0)
    }

    pub(crate) fn set_status(
        &self,
        kind: SalesKind,
        doc: &Header,
        status: SalesStatus,
        now: i64,
    ) -> Stored<()> {
        let customer = &doc.customer;
        self.tx.execute(
            &format!(
                "UPDATE {} SET status = $2, updated_at_ms = $3, customer_code = $4,
                    customer_name = $5, customer_address = $6, customer_city = $7, customer_tax_id = $8,
                    version = version + 1, changed_by = $9, changed_at_ms = $10
                 WHERE id = $1",
                kind.table(),
            ),
            &[
                &doc.id,
                &status.key(),
                &now,
                &customer.code,
                &customer.name,
                &customer.address,
                &customer.city,
                &customer.tax_id,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }

    pub(crate) fn delete_draft(&self, kind: SalesKind, id: &str) -> Stored<()> {
        self.tx.execute(
            &format!("DELETE FROM {} WHERE id = $1", kind.table()),
            &[&id],
        )?;
        Ok(())
    }

    pub(crate) fn lines(&self, kind: SalesKind, id: &str) -> Stored<Vec<Line>> {
        let Some(table) = kind.line_table() else {
            return Ok(Vec::new());
        };
        let extra = match kind {
            SalesKind::Order => "wristband_id, wristband_name, NULL::TEXT",
            SalesKind::Delivery | SalesKind::Invoice => "NULL::TEXT, NULL::TEXT, order_line_id",
            _ => "NULL::TEXT, NULL::TEXT, NULL::TEXT",
        };
        self.tx
            .query(
                &format!(
                    "SELECT id, description, quantity, price_sen, discount_bp, amount_sen, {extra}
                     FROM {table} WHERE doc_id = $1 ORDER BY position"
                ),
                &[&id],
            )?
            .iter()
            .map(read_line)
            .collect()
    }

    pub(crate) fn replace_lines(&self, kind: SalesKind, id: &str, lines: &[Line]) -> Stored<()> {
        let Some(table) = kind.line_table() else {
            return Ok(());
        };
        self.tx
            .execute(&format!("DELETE FROM {table} WHERE doc_id = $1"), &[&id])?;
        let (extra_columns, extra_values) = match kind {
            SalesKind::Order => (", wristband_id, wristband_name", ", $11, $12"),
            SalesKind::Delivery | SalesKind::Invoice => (", order_line_id", ", $11"),
            _ => ("", ""),
        };
        let insert = format!(
            "INSERT INTO {table}
                (id, doc_id, position, description, quantity, price_sen, discount_bp, amount_sen,
                 changed_by, changed_at_ms {extra_columns})
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10 {extra_values})"
        );
        for (position, line) in lines.iter().enumerate() {
            let position = position as i64;
            let quantity = i64::from(line.quantity);
            let discount_bp = i64::from(line.discount_bp);
            let wristband_id = line.wristband.as_ref().map(|w| w.id.as_str());
            let wristband_name = line.wristband.as_ref().map(|w| w.name.as_str());
            let mut values: Vec<&(dyn ToSql + Sync)> = vec![
                &line.id,
                &id,
                &position,
                &line.description,
                &quantity,
                &line.price_sen,
                &discount_bp,
                &line.amount_sen,
                &self.audit.user_id,
                &self.audit.at_ms,
            ];
            match kind {
                SalesKind::Order => {
                    values.extend([&wristband_id as &(dyn ToSql + Sync), &wristband_name]);
                }
                SalesKind::Delivery | SalesKind::Invoice => values.push(&line.order_line_id),
                _ => {}
            }
            self.tx.execute(&insert, &values)?;
        }
        Ok(())
    }

    pub(crate) fn order_progress(&self, id: &str) -> Stored<Vec<(Line, u32, u32)>> {
        self.tx
            .query(
                "SELECT l.id, l.description, l.quantity, l.price_sen, l.discount_bp, l.amount_sen,
                    l.wristband_id, l.wristband_name, NULL::TEXT,
                    COALESCE(d.quantity, 0)::BIGINT, COALESCE(i.quantity, 0)::BIGINT
             FROM sales.order_lines l
             LEFT JOIN (
                 SELECT dl.order_line_id, SUM(dl.quantity)::BIGINT AS quantity
                 FROM sales.delivery_lines dl JOIN sales.deliveries d ON d.id = dl.doc_id
                 WHERE d.order_id = $1 AND d.status = 'delivered' GROUP BY dl.order_line_id
             ) d ON d.order_line_id = l.id
             LEFT JOIN (
                 SELECT il.order_line_id, SUM(il.quantity)::BIGINT AS quantity
                 FROM sales.invoice_lines il JOIN sales.invoices i ON i.id = il.doc_id
                 WHERE i.order_id = $1 AND i.status = 'issued' GROUP BY il.order_line_id
             ) i ON i.order_line_id = l.id
             WHERE l.doc_id = $1 ORDER BY l.position",
                &[&id],
            )?
            .iter()
            .map(|row| {
                Ok((
                    read_line(row)?,
                    row.try_get::<_, i64>(9)? as u32,
                    row.try_get::<_, i64>(10)? as u32,
                ))
            })
            .collect()
    }

    pub(crate) fn link(&self, kind: SalesKind, id: &str) -> Stored<Option<SalesLinkDto>> {
        self.tx
            .query_opt(
                &format!(
                    "SELECT id, number, status FROM {} WHERE id = $1",
                    kind.table()
                ),
                &[&id],
            )?
            .map(|row| read_link(kind, &row))
            .transpose()
    }

    pub(crate) fn children(&self, kind: SalesKind, source_id: &str) -> Stored<Vec<SalesLinkDto>> {
        let Some(column) = kind.source_column() else {
            return Ok(Vec::new());
        };
        self.tx
            .query(
                &format!(
                    "SELECT id, number, status FROM {} WHERE {column} = $1
                     ORDER BY created_at_ms, id COLLATE \"C\"",
                    kind.table(),
                ),
                &[&source_id],
            )?
            .iter()
            .map(|row| read_link(kind, row))
            .collect()
    }

    pub(crate) fn customer_references(&self, id: &str) -> Stored<u32> {
        let count: i64 = self
            .tx
            .query_one(
                "SELECT (SELECT COUNT(*) FROM sales.quotations WHERE customer_id = $1)
                      + (SELECT COUNT(*) FROM sales.orders WHERE customer_id = $1)
                      + (SELECT COUNT(*) FROM sales.deliveries WHERE customer_id = $1)
                      + (SELECT COUNT(*) FROM sales.invoices WHERE customer_id = $1)
                      + (SELECT COUNT(*) FROM sales.payments WHERE customer_id = $1)",
                &[&id],
            )?
            .try_get(0)?;
        Ok(count as u32)
    }

    pub(crate) fn get_company(&self) -> Stored<SalesCompany> {
        let row = self.tx.query_one(
            "SELECT name, address, phone, email, tax_id, bank_details, invoice_footer
             FROM sales.company WHERE id = 1",
            &[],
        )?;
        Ok(SalesCompany {
            name: row.try_get(0)?,
            address: row.try_get(1)?,
            phone: row.try_get(2)?,
            email: row.try_get(3)?,
            tax_id: row.try_get(4)?,
            bank_details: row.try_get(5)?,
            invoice_footer: row.try_get(6)?,
        })
    }

    pub(crate) fn save_company(&self, input: &SalesCompany) -> Stored<()> {
        self.tx.execute(
            "UPDATE sales.company SET name = $1, address = $2, phone = $3, email = $4,
                tax_id = $5, bank_details = $6, invoice_footer = $7,
                changed_by = $8, changed_at_ms = $9 WHERE id = 1",
            &[
                &input.name,
                &input.address,
                &input.phone,
                &input.email,
                &input.tax_id,
                &input.bank_details,
                &input.invoice_footer,
                &self.audit.user_id,
                &self.audit.at_ms,
            ],
        )?;
        Ok(())
    }
}

fn read_header(row: &Row) -> Stored<Header> {
    let project_id: Option<String> = row.try_get(15)?;
    let method: Option<String> = row.try_get(22)?;
    Ok(Header {
        id: row.try_get(0)?,
        number: row.try_get(1)?,
        status: status(row, 2)?,
        date: row.try_get(3)?,
        customer: CustomerSnapshot {
            id: row.try_get(4)?,
            code: row.try_get(5)?,
            name: row.try_get(6)?,
            address: row.try_get(7)?,
            city: row.try_get(8)?,
            tax_id: row.try_get(9)?,
        },
        tax_rate_bp: row.try_get::<_, Option<i64>>(10)?.map(|rate| rate as u32),
        notes: row.try_get(11)?,
        created_at_ms: row.try_get(12)?,
        updated_at_ms: row.try_get(13)?,
        source_id: row.try_get(14)?,
        project: project_id
            .map(|id| -> Stored<_> {
                Ok(ProjectSnapshot {
                    id,
                    name: row.try_get(16)?,
                })
            })
            .transpose()?,
        valid_until: row.try_get(17)?,
        due_date: row.try_get(18)?,
        amounts: Amounts {
            subtotal: row.try_get(19)?,
            tax: row.try_get(20)?,
            total: row.try_get(21)?,
        },
        method: method
            .map(|key| {
                PaymentMethod::from_key(&key)
                    .ok_or_else(|| StoreError::Corrupt(format!("payment method {key}")))
            })
            .transpose()?,
        reference: row.try_get(23)?,
        paid_sen: row.try_get(24)?,
        version: row.try_get(25)?,
    })
}

fn read_line(row: &Row) -> Stored<Line> {
    let wristband_id: Option<String> = row.try_get(6)?;
    Ok(Line {
        id: row.try_get(0)?,
        description: row.try_get(1)?,
        quantity: row.try_get::<_, i64>(2)? as u32,
        price_sen: row.try_get(3)?,
        discount_bp: row.try_get::<_, i64>(4)? as u32,
        amount_sen: row.try_get(5)?,
        wristband: wristband_id
            .map(|id| -> Stored<_> {
                Ok(WristbandSnapshot {
                    id,
                    name: row.try_get(7)?,
                })
            })
            .transpose()?,
        order_line_id: row.try_get(8)?,
    })
}

fn read_link(kind: SalesKind, row: &Row) -> Stored<SalesLinkDto> {
    Ok(SalesLinkDto {
        kind,
        id: row.try_get(0)?,
        number: row.try_get(1)?,
        status: status(row, 2)?,
    })
}

fn status(row: &Row, column: usize) -> Stored<SalesStatus> {
    let key: String = row.try_get(column)?;
    SalesStatus::from_key(&key).ok_or_else(|| StoreError::Corrupt(format!("sales status {key}")))
}
