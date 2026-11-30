use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{
    ImportCount, ImportError,
    copy::{Column, Kind::*, Table, col, copy_table},
};

pub(super) const TABLES: &[(&str, &str)] = &[
    ("purchasing.orders", "TRUE"),
    ("purchasing.order_lines", "TRUE"),
    ("purchasing.receipts", "TRUE"),
    ("purchasing.receipt_lines", "TRUE"),
    ("purchasing.bills", "TRUE"),
    ("purchasing.bill_lines", "TRUE"),
    ("purchasing.payments", "TRUE"),
];

/// The columns every document table shares, then `extra`.
fn document(extra: &[Column]) -> Vec<Column> {
    let mut columns = vec![
        col("id", Text),
        col("number", Text),
        col("year", Int),
        col("sequence", Int),
        col("status", Text),
        col("deleted", Bool),
        col("date", Text),
        col("supplier_id", Text),
        col("supplier_code", Text),
        col("supplier_name", Text),
        col("supplier_address", Text),
        col("supplier_city", Text),
        col("supplier_tax_id", Text),
        col("supplier_terms_days", Int),
        col("notes", Text),
    ];
    columns.extend(extra.iter().map(|c| col(c.name, c.kind)));
    columns
}

pub(super) fn import_purchasing(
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
    let orders = copy(
        "purchasing_orders",
        "purchasing.orders",
        document(&[
            col("expected_date", Text),
            col("tax_rate_bp", Int),
            col("total_sen", Int),
        ]),
        "year, sequence",
    )?;
    let order_lines = copy(
        "purchasing_order_lines",
        "purchasing.order_lines",
        vec![
            col("id", Text),
            col("order_id", Text),
            col("position", Int),
            col("item_id", Text),
            col("item_code", Text),
            col("item_name", Text),
            col("uom", Text),
            col("description", Text),
            col("quantity_milli", Int),
            col("unit_price_sen", Int),
            col("discount_bp", Int),
        ],
        "order_id, position",
    )?;
    let receipts = copy(
        "purchasing_receipts",
        "purchasing.receipts",
        document(&[col("order_id", Text)]),
        "year, sequence",
    )?;
    let lines = |src_table: &str, dst: &str| {
        copy(
            src_table,
            dst,
            vec![
                col("document_id", Text),
                col("order_line_id", Text),
                col("quantity_milli", Int),
            ],
            "document_id, order_line_id",
        )
    };
    let receipt_lines = lines("purchasing_receipt_lines", "purchasing.receipt_lines")?;
    let bills = copy(
        "purchasing_bills",
        "purchasing.bills",
        document(&[
            col("order_id", Text),
            col("invoice_number", Text),
            col("due_date", Text),
            col("total_sen", Int),
        ]),
        "year, sequence",
    )?;
    let bill_lines = lines("purchasing_bill_lines", "purchasing.bill_lines")?;
    let payments = copy(
        "purchasing_payments",
        "purchasing.payments",
        document(&[
            col("bill_id", Text),
            col("total_sen", Int),
            col("method", Text),
            col("reference", Text),
        ]),
        "year, sequence",
    )?;
    Ok(ImportCount {
        module: "purchasing",
        tables: vec![
            ("orders", orders),
            ("order_lines", order_lines),
            ("receipts", receipts),
            ("receipt_lines", receipt_lines),
            ("bills", bills),
            ("bill_lines", bill_lines),
            ("payments", payments),
        ],
        skipped: Vec::new(),
    })
}
