//! SQLite rows and queries owned by Sales.

use rusqlite::{Connection, OptionalExtension, Row, ToSql, params, params_from_iter, types::Type};

use crate::{
    CustomerSnapshot, InvoiceReportRow, PaymentMethod, ProjectSnapshot, SalesCompany, SalesKind,
    SalesLinkDto, SalesStatus, WristbandSnapshot,
    domain::{Amounts, next_number},
};

pub(crate) struct SqliteSales<'a>(pub(crate) &'a Connection);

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
            Self::Quotation => "sales_quotations",
            Self::Order => "sales_orders",
            Self::Delivery => "sales_deliveries",
            Self::Invoice => "sales_invoices",
            Self::Payment => "sales_payments",
        }
    }

    const fn line_table(self) -> Option<&'static str> {
        match self {
            Self::Quotation => Some("sales_quotation_lines"),
            Self::Order => Some("sales_order_lines"),
            Self::Delivery => Some("sales_delivery_lines"),
            Self::Invoice => Some("sales_invoice_lines"),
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
            ("NULL", "NULL")
        };
        let valid_until = if self == Self::Quotation {
            "valid_until"
        } else {
            "NULL"
        };
        let due_date = if self == Self::Invoice {
            "due_date"
        } else {
            "NULL"
        };
        let paid = if self == Self::Invoice {
            "COALESCE((SELECT SUM(p.amount_sen) FROM sales_payments p
             WHERE p.invoice_id = doc.id AND p.status = 'recorded'), 0)"
        } else {
            "0"
        };
        let amounts = if self == Self::Payment {
            "0, 0, amount_sen, method, reference"
        } else {
            "subtotal_sen, tax_sen, total_sen, NULL, ''"
        };
        format!(
            "SELECT id, number, status, date, customer_id, customer_code, customer_name,
                    customer_address, customer_city, customer_tax_id, tax_rate_bp, notes,
                    created_at_ms, updated_at_ms, {}, {project_id}, {project_name},
                    {valid_until}, {due_date}, {amounts}, {paid}
             FROM {} AS doc",
            self.source_column().unwrap_or("NULL"),
            self.table(),
        )
    }
}

impl SqliteSales<'_> {
    pub(crate) fn invoice_report_rows(
        &self,
        from: Option<&str>,
        to: &str,
        as_of: &str,
    ) -> rusqlite::Result<Vec<InvoiceReportRow>> {
        let mut stmt = self.0.prepare(
            "SELECT i.id, i.number, i.date, i.due_date, i.customer_id, i.customer_code,
                    i.customer_name, o.project_id, o.project_name, i.subtotal_sen, i.tax_sen,
                    i.total_sen,
                    COALESCE((SELECT SUM(p.amount_sen) FROM sales_payments p
                              WHERE p.invoice_id = i.id AND p.status = 'recorded'
                                AND p.date <= ?3), 0)
             FROM sales_invoices i JOIN sales_orders o ON o.id = i.order_id
             WHERE i.status = 'issued' AND (?1 IS NULL OR i.date >= ?1) AND i.date <= ?2
             ORDER BY i.date, i.number",
        )?;
        stmt.query_map(params![from, to, as_of], |row| {
            let project = match row.get::<_, Option<String>>(7)? {
                Some(id) => Some(ProjectSnapshot {
                    id,
                    name: row.get(8)?,
                }),
                None => None,
            };
            Ok(InvoiceReportRow {
                id: row.get(0)?,
                number: row.get(1)?,
                date: row.get(2)?,
                due_date: row.get(3)?,
                customer_id: row.get(4)?,
                customer_code: row.get(5)?,
                customer_name: row.get(6)?,
                project,
                subtotal_sen: row.get(9)?,
                tax_sen: row.get(10)?,
                total_sen: row.get(11)?,
                paid_sen: row.get(12)?,
                status: SalesStatus::Issued,
            })
        })?
        .collect()
    }

    pub(crate) fn atomically<T, E: From<rusqlite::Error>>(
        &self,
        f: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        self.0.execute_batch("SAVEPOINT sales_op")?;
        let result = f().and_then(|out| {
            self.0.execute_batch("RELEASE sales_op")?;
            Ok(out)
        });
        if result.is_err() {
            let _ = self
                .0
                .execute_batch("ROLLBACK TO sales_op; RELEASE sales_op");
        }
        result
    }

    pub(crate) fn assign_number(&self, kind: SalesKind, year: i32) -> rusqlite::Result<String> {
        let prefix = kind.prefix();
        let existing = self.0.query_row(
            "INSERT INTO sales_number_sequences (prefix, year, sequence) VALUES (?1, ?2, 1)
             ON CONFLICT(prefix, year) DO UPDATE SET sequence = sequence + 1
             RETURNING sequence - 1",
            params![prefix, year],
            |row| row.get(0),
        )?;
        Ok(next_number(prefix, year, existing))
    }

    pub(crate) fn list(&self, kind: SalesKind) -> rusqlite::Result<Vec<Header>> {
        self.0
            .prepare(&format!(
                "{} ORDER BY created_at_ms DESC, id DESC",
                kind.select(),
            ))?
            .query_map([], read_header)?
            .collect()
    }

    pub(crate) fn find(&self, kind: SalesKind, id: &str) -> rusqlite::Result<Option<Header>> {
        self.0
            .query_row(
                &format!("{} WHERE id = ?1", kind.select()),
                [id],
                read_header,
            )
            .optional()
    }

    pub(crate) fn insert(&self, kind: SalesKind, doc: &Header) -> rusqlite::Result<()> {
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
        let mut values: Vec<&dyn ToSql> = vec![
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
            &doc.tax_rate_bp,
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
                values.extend([&project_id as &dyn ToSql, &project_name]);
            }
            SalesKind::Delivery => {}
            SalesKind::Invoice => {
                columns.push("due_date");
                values.push(&doc.due_date);
            }
            SalesKind::Payment => {
                columns.extend(["amount_sen", "method", "reference"]);
                values.extend([&doc.amounts.total as &dyn ToSql, &method, &doc.reference]);
            }
        }
        if kind != SalesKind::Payment {
            columns.extend(["subtotal_sen", "tax_sen", "total_sen"]);
            values.extend([
                &doc.amounts.subtotal as &dyn ToSql,
                &doc.amounts.tax,
                &doc.amounts.total,
            ]);
        }
        let placeholders = vec!["?"; values.len()].join(", ");
        self.0.execute(
            &format!(
                "INSERT INTO {} ({}) VALUES ({placeholders})",
                kind.table(),
                columns.join(", ")
            ),
            params_from_iter(values),
        )?;
        Ok(())
    }

    pub(crate) fn save_draft(&self, kind: SalesKind, doc: &Header) -> rusqlite::Result<()> {
        let customer = &doc.customer;
        let mut values: Vec<&dyn ToSql> = vec![
            &doc.id,
            &doc.date,
            &customer.id,
            &customer.code,
            &customer.name,
            &customer.address,
            &customer.city,
            &customer.tax_id,
            &doc.tax_rate_bp,
            &doc.notes,
            &doc.updated_at_ms,
            &doc.amounts.subtotal,
            &doc.amounts.tax,
            &doc.amounts.total,
        ];
        let project_id = doc.project.as_ref().map(|p| p.id.as_str());
        let project_name = doc.project.as_ref().map(|p| p.name.as_str());
        let extra = match kind {
            SalesKind::Quotation => {
                values.push(&doc.valid_until);
                ", valid_until = ?15"
            }
            SalesKind::Order => {
                values.extend([&project_id as &dyn ToSql, &project_name]);
                ", project_id = ?15, project_name = ?16"
            }
            SalesKind::Invoice => {
                values.push(&doc.due_date);
                ", due_date = ?15"
            }
            SalesKind::Delivery => "",
            SalesKind::Payment => unreachable!("payments have no draft"),
        };
        self.0.execute(
            &format!(
                "UPDATE {} SET date = ?2, customer_id = ?3, customer_code = ?4, customer_name = ?5,
                    customer_address = ?6, customer_city = ?7, customer_tax_id = ?8, tax_rate_bp = ?9,
                    notes = ?10, updated_at_ms = ?11, subtotal_sen = ?12, tax_sen = ?13, total_sen = ?14
                    {extra} WHERE id = ?1",
                kind.table(),
            ),
            params_from_iter(values),
        )?;
        Ok(())
    }

    pub(crate) fn set_status(
        &self,
        kind: SalesKind,
        doc: &Header,
        status: SalesStatus,
        now: i64,
    ) -> rusqlite::Result<()> {
        let customer = &doc.customer;
        self.0.execute(
            &format!(
                "UPDATE {} SET status = ?2, updated_at_ms = ?3, customer_code = ?4,
                    customer_name = ?5, customer_address = ?6, customer_city = ?7, customer_tax_id = ?8
                 WHERE id = ?1",
                kind.table(),
            ),
            params![doc.id, status.key(), now, customer.code, customer.name,
                customer.address, customer.city, customer.tax_id],
        )?;
        Ok(())
    }

    pub(crate) fn delete_draft(&self, kind: SalesKind, id: &str) -> rusqlite::Result<()> {
        self.0
            .execute(&format!("DELETE FROM {} WHERE id = ?1", kind.table()), [id])?;
        Ok(())
    }

    pub(crate) fn lines(&self, kind: SalesKind, id: &str) -> rusqlite::Result<Vec<Line>> {
        let Some(table) = kind.line_table() else {
            return Ok(Vec::new());
        };
        let extra = match kind {
            SalesKind::Order => "wristband_id, wristband_name, NULL",
            SalesKind::Delivery | SalesKind::Invoice => "NULL, NULL, order_line_id",
            _ => "NULL, NULL, NULL",
        };
        self.0
            .prepare(&format!(
                "SELECT id, description, quantity, price_sen, discount_bp, amount_sen, {extra}
             FROM {table} WHERE doc_id = ?1 ORDER BY position"
            ))?
            .query_map([id], read_line)?
            .collect()
    }

    pub(crate) fn replace_lines(
        &self,
        kind: SalesKind,
        id: &str,
        lines: &[Line],
    ) -> rusqlite::Result<()> {
        let Some(table) = kind.line_table() else {
            return Ok(());
        };
        self.0
            .execute(&format!("DELETE FROM {table} WHERE doc_id = ?1"), [id])?;
        let (extra_columns, extra_values) = match kind {
            SalesKind::Order => (", wristband_id, wristband_name", ", ?9, ?10"),
            SalesKind::Delivery | SalesKind::Invoice => (", order_line_id", ", ?9"),
            _ => ("", ""),
        };
        let mut insert = self.0.prepare(&format!(
            "INSERT INTO {table}
                (id, doc_id, position, description, quantity, price_sen, discount_bp, amount_sen {extra_columns})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8 {extra_values})"
        ))?;
        for (position, line) in lines.iter().enumerate() {
            let position = position as i64;
            let wristband_id = line.wristband.as_ref().map(|w| w.id.as_str());
            let wristband_name = line.wristband.as_ref().map(|w| w.name.as_str());
            let mut values: Vec<&dyn ToSql> = vec![
                &line.id,
                &id,
                &position,
                &line.description,
                &line.quantity,
                &line.price_sen,
                &line.discount_bp,
                &line.amount_sen,
            ];
            match kind {
                SalesKind::Order => values.extend([&wristband_id as &dyn ToSql, &wristband_name]),
                SalesKind::Delivery | SalesKind::Invoice => values.push(&line.order_line_id),
                _ => {}
            }
            insert.execute(params_from_iter(values))?;
        }
        Ok(())
    }

    pub(crate) fn order_progress(&self, id: &str) -> rusqlite::Result<Vec<(Line, u32, u32)>> {
        self.0
            .prepare(
                "SELECT l.id, l.description, l.quantity, l.price_sen, l.discount_bp, l.amount_sen,
                    l.wristband_id, l.wristband_name, NULL,
                    COALESCE(d.quantity, 0), COALESCE(i.quantity, 0)
             FROM sales_order_lines l
             LEFT JOIN (
                 SELECT order_line_id, SUM(quantity) quantity
                 FROM sales_delivery_lines dl JOIN sales_deliveries d ON d.id = dl.doc_id
                 WHERE d.order_id = ?1 AND d.status = 'delivered' GROUP BY order_line_id
             ) d ON d.order_line_id = l.id
             LEFT JOIN (
                 SELECT order_line_id, SUM(quantity) quantity
                 FROM sales_invoice_lines il JOIN sales_invoices i ON i.id = il.doc_id
                 WHERE i.order_id = ?1 AND i.status = 'issued' GROUP BY order_line_id
             ) i ON i.order_line_id = l.id
             WHERE l.doc_id = ?1 ORDER BY l.position",
            )?
            .query_map([id], |row| Ok((read_line(row)?, row.get(9)?, row.get(10)?)))?
            .collect()
    }

    pub(crate) fn link(&self, kind: SalesKind, id: &str) -> rusqlite::Result<Option<SalesLinkDto>> {
        self.0
            .query_row(
                &format!(
                    "SELECT id, number, status FROM {} WHERE id = ?1",
                    kind.table()
                ),
                [id],
                |row| read_link(kind, row),
            )
            .optional()
    }

    pub(crate) fn children(
        &self,
        kind: SalesKind,
        source_id: &str,
    ) -> rusqlite::Result<Vec<SalesLinkDto>> {
        let Some(column) = kind.source_column() else {
            return Ok(Vec::new());
        };
        self.0
            .prepare(&format!(
                "SELECT id, number, status FROM {} WHERE {column} = ?1 ORDER BY created_at_ms, id",
                kind.table(),
            ))?
            .query_map([source_id], |row| read_link(kind, row))?
            .collect()
    }

    pub(crate) fn customer_references(&self, id: &str) -> rusqlite::Result<u32> {
        self.0.query_row(
            "SELECT (SELECT COUNT(*) FROM sales_quotations WHERE customer_id = ?1)
                  + (SELECT COUNT(*) FROM sales_orders WHERE customer_id = ?1)
                  + (SELECT COUNT(*) FROM sales_deliveries WHERE customer_id = ?1)
                  + (SELECT COUNT(*) FROM sales_invoices WHERE customer_id = ?1)
                  + (SELECT COUNT(*) FROM sales_payments WHERE customer_id = ?1)",
            [id],
            |row| row.get(0),
        )
    }

    pub(crate) fn get_company(&self) -> rusqlite::Result<SalesCompany> {
        self.0.query_row(
            "SELECT name, address, phone, email, tax_id, bank_details, invoice_footer
             FROM sales_company WHERE id = 1",
            [],
            |row| {
                Ok(SalesCompany {
                    name: row.get(0)?,
                    address: row.get(1)?,
                    phone: row.get(2)?,
                    email: row.get(3)?,
                    tax_id: row.get(4)?,
                    bank_details: row.get(5)?,
                    invoice_footer: row.get(6)?,
                })
            },
        )
    }

    pub(crate) fn save_company(&self, input: &SalesCompany) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE sales_company SET name = ?1, address = ?2, phone = ?3, email = ?4,
                tax_id = ?5, bank_details = ?6, invoice_footer = ?7 WHERE id = 1",
            params![
                input.name,
                input.address,
                input.phone,
                input.email,
                input.tax_id,
                input.bank_details,
                input.invoice_footer
            ],
        )?;
        Ok(())
    }
}

fn read_header(row: &Row<'_>) -> rusqlite::Result<Header> {
    let project_id: Option<String> = row.get(15)?;
    let method: Option<String> = row.get(22)?;
    Ok(Header {
        id: row.get(0)?,
        number: row.get(1)?,
        status: status(row, 2)?,
        date: row.get(3)?,
        customer: CustomerSnapshot {
            id: row.get(4)?,
            code: row.get(5)?,
            name: row.get(6)?,
            address: row.get(7)?,
            city: row.get(8)?,
            tax_id: row.get(9)?,
        },
        tax_rate_bp: row.get(10)?,
        notes: row.get(11)?,
        created_at_ms: row.get(12)?,
        updated_at_ms: row.get(13)?,
        source_id: row.get(14)?,
        project: project_id
            .map(|id| -> rusqlite::Result<_> {
                Ok(ProjectSnapshot {
                    id,
                    name: row.get(16)?,
                })
            })
            .transpose()?,
        valid_until: row.get(17)?,
        due_date: row.get(18)?,
        amounts: Amounts {
            subtotal: row.get(19)?,
            tax: row.get(20)?,
            total: row.get(21)?,
        },
        method: method
            .map(|key| PaymentMethod::from_key(&key).ok_or_else(|| unknown_key(22, &key)))
            .transpose()?,
        reference: row.get(23)?,
        paid_sen: row.get(24)?,
    })
}

fn read_line(row: &Row<'_>) -> rusqlite::Result<Line> {
    let wristband_id: Option<String> = row.get(6)?;
    Ok(Line {
        id: row.get(0)?,
        description: row.get(1)?,
        quantity: row.get(2)?,
        price_sen: row.get(3)?,
        discount_bp: row.get(4)?,
        amount_sen: row.get(5)?,
        wristband: wristband_id
            .map(|id| -> rusqlite::Result<_> {
                Ok(WristbandSnapshot {
                    id,
                    name: row.get(7)?,
                })
            })
            .transpose()?,
        order_line_id: row.get(8)?,
    })
}

fn read_link(kind: SalesKind, row: &Row<'_>) -> rusqlite::Result<SalesLinkDto> {
    Ok(SalesLinkDto {
        kind,
        id: row.get(0)?,
        number: row.get(1)?,
        status: status(row, 2)?,
    })
}

fn status(row: &Row<'_>, column: usize) -> rusqlite::Result<SalesStatus> {
    let key = row.get_ref(column)?.as_str()?;
    SalesStatus::from_key(key).ok_or_else(|| unknown_key(column, key))
}

fn unknown_key(column: usize, key: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        Type::Text,
        format!("Unknown sales key: {key}").into(),
    )
}
