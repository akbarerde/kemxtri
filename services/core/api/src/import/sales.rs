use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{
    ImportCount, ImportError,
    copy::{Column, Kind::*, Table, col, copy_table},
};

// The company row is created by the migration, so it is not a content check.
pub(super) const TABLES: &[(&str, &str)] = &[
    ("sales.quotations", "TRUE"),
    ("sales.quotation_lines", "TRUE"),
    ("sales.orders", "TRUE"),
    ("sales.order_lines", "TRUE"),
    ("sales.deliveries", "TRUE"),
    ("sales.delivery_lines", "TRUE"),
    ("sales.invoices", "TRUE"),
    ("sales.invoice_lines", "TRUE"),
    ("sales.payments", "TRUE"),
    ("sales.number_sequences", "TRUE"),
];

/// The columns every document table shares, then `extra`.
fn document(extra: &[Column]) -> Vec<Column> {
    let mut columns = vec![
        col("id", Text),
        col("number", Text),
        col("status", Text),
        col("date", Text),
        col("customer_id", Text),
        col("customer_code", Text),
        col("customer_name", Text),
        col("customer_address", Text),
        col("customer_city", Text),
        col("customer_tax_id", Text),
        col("tax_rate_bp", Int),
        col("notes", Text),
        col("created_at_ms", Int),
        col("updated_at_ms", Int),
    ];
    columns.extend(extra.iter().map(|c| col(c.name, c.kind)));
    columns
}

/// The columns every line table shares, then `extra`.
fn line(extra: &[Column]) -> Vec<Column> {
    let mut columns = vec![
        col("id", Text),
        col("doc_id", Text),
        col("position", Int),
        col("description", Text),
        col("quantity", Int),
        col("price_sen", Int),
        col("discount_bp", Int),
        col("amount_sen", Int),
    ];
    columns.extend(extra.iter().map(|c| col(c.name, c.kind)));
    columns
}

const AMOUNTS: [(&str, super::copy::Kind); 3] =
    [("subtotal_sen", Int), ("tax_sen", Int), ("total_sen", Int)];

fn amounts() -> Vec<Column> {
    AMOUNTS
        .iter()
        .map(|(name, kind)| col(name, *kind))
        .collect()
}

pub(super) fn import_sales(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
) -> Result<ImportCount, ImportError> {
    let copy = |src_table: &str, dst: &str, columns: Vec<Column>, order_by: &str| {
        copy_table(
            src,
            tx,
            audit,
            &Table::new(src_table, dst, &columns, order_by),
        )
    };
    let mut quotation = vec![col("valid_until", Text)];
    quotation.extend(amounts());
    let quotations = copy(
        "sales_quotations",
        "sales.quotations",
        document(&quotation),
        "created_at_ms, id",
    )?;
    let quotation_lines = copy(
        "sales_quotation_lines",
        "sales.quotation_lines",
        line(&[]),
        "doc_id, position",
    )?;

    let mut order = vec![
        col("quotation_id", Text),
        col("project_id", Text),
        col("project_name", Text),
    ];
    order.extend(amounts());
    let orders = copy(
        "sales_orders",
        "sales.orders",
        document(&order),
        "created_at_ms, id",
    )?;
    let order_lines = copy(
        "sales_order_lines",
        "sales.order_lines",
        line(&[col("wristband_id", Text), col("wristband_name", Text)]),
        "doc_id, position",
    )?;

    let mut delivery = vec![col("order_id", Text)];
    delivery.extend(amounts());
    let deliveries = copy(
        "sales_deliveries",
        "sales.deliveries",
        document(&delivery),
        "created_at_ms, id",
    )?;
    let delivery_lines = copy(
        "sales_delivery_lines",
        "sales.delivery_lines",
        line(&[col("order_line_id", Text)]),
        "doc_id, position",
    )?;

    let mut invoice = vec![col("order_id", Text), col("due_date", Text)];
    invoice.extend(amounts());
    let invoices = copy(
        "sales_invoices",
        "sales.invoices",
        document(&invoice),
        "created_at_ms, id",
    )?;
    let invoice_lines = copy(
        "sales_invoice_lines",
        "sales.invoice_lines",
        line(&[col("order_line_id", Text)]),
        "doc_id, position",
    )?;

    let payments = copy(
        "sales_payments",
        "sales.payments",
        document(&[
            col("invoice_id", Text),
            col("amount_sen", Int),
            col("method", Text),
            col("reference", Text),
        ]),
        "created_at_ms, id",
    )?;

    let company = copy_table(
        src,
        tx,
        audit,
        &Table::new(
            "sales_company",
            "sales.company",
            &[
                col("id", Int),
                col("name", Text),
                col("address", Text),
                col("phone", Text),
                col("email", Text),
                col("tax_id", Text),
                col("bank_details", Text),
                col("invoice_footer", Text),
            ],
            "id",
        )
        .with_conflict(
            "ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, address = EXCLUDED.address,
                phone = EXCLUDED.phone, email = EXCLUDED.email, tax_id = EXCLUDED.tax_id,
                bank_details = EXCLUDED.bank_details, invoice_footer = EXCLUDED.invoice_footer,
                changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms",
        ),
    )?;
    let sequences = copy(
        "sales_number_sequences",
        "sales.number_sequences",
        vec![col("prefix", Text), col("year", Int), col("sequence", Int)],
        "prefix, year",
    )?;
    Ok(ImportCount {
        module: "sales",
        tables: vec![
            ("quotations", quotations),
            ("quotation_lines", quotation_lines),
            ("orders", orders),
            ("order_lines", order_lines),
            ("deliveries", deliveries),
            ("delivery_lines", delivery_lines),
            ("invoices", invoices),
            ("invoice_lines", invoice_lines),
            ("payments", payments),
            ("company", company),
            ("number_sequences", sequences),
        ],
        skipped: Vec::new(),
    })
}
