use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{ExpenseDto, ExpenseInput, ExpenseStatus, SupplierSnapshot, domain::expense_amounts};

const COLUMNS: &str = "id, number, status, date, expense_account_id, paid_from_id,
    amount_sen, vat_bp, supplier_id, supplier_code, supplier_name, reference, notes, entry_id";

fn read(row: &Row<'_>) -> rusqlite::Result<ExpenseDto> {
    let amount: i64 = row.get(6)?;
    let vat_bp = row.get(7)?;
    let (tax, total) = expense_amounts(amount, vat_bp).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            6,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })?;
    let supplier = if let Some(id) = row.get(8)? {
        Some(SupplierSnapshot {
            id,
            code: row.get(9)?,
            name: row.get(10)?,
        })
    } else {
        None
    };
    Ok(ExpenseDto {
        id: row.get(0)?,
        number: row.get(1)?,
        status: row.get(2)?,
        date: row.get(3)?,
        expense_account_id: row.get(4)?,
        paid_from_id: row.get(5)?,
        amount_sen: amount.to_string(),
        vat_bp,
        tax_sen: tax.to_string(),
        total_sen: total.to_string(),
        supplier,
        reference: row.get(11)?,
        notes: row.get(12)?,
        entry_id: row.get(13)?,
    })
}

pub(crate) fn list(conn: &Connection) -> rusqlite::Result<Vec<ExpenseDto>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM finance_expenses WHERE deleted = 0 ORDER BY date DESC, id DESC"
    ))?;
    stmt.query_map([], read)?.collect()
}

pub(crate) fn find(conn: &Connection, id: &str) -> rusqlite::Result<Option<ExpenseDto>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM finance_expenses WHERE id = ?1 AND deleted = 0"),
        [id],
        read,
    )
    .optional()
}

pub(crate) fn insert_draft(
    conn: &Connection,
    id: &str,
    number: &str,
    date: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO finance_expenses (id, number, date, status) VALUES (?1, ?2, ?3, 'draft')",
        params![id, number, date],
    )?;
    Ok(())
}

pub(crate) fn save_draft(
    conn: &Connection,
    id: &str,
    input: &ExpenseInput,
    amount: i64,
    supplier: Option<&SupplierSnapshot>,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_expenses SET date = ?2, expense_account_id = ?3, paid_from_id = ?4,
             amount_sen = ?5, vat_bp = ?6, reference = ?7, notes = ?8, supplier_id = ?9,
             supplier_code = ?10, supplier_name = ?11 WHERE id = ?1",
        params![
            id,
            input.date,
            input.expense_account_id,
            input.paid_from_id,
            amount,
            input.vat_bp,
            input.reference,
            input.notes,
            supplier.map(|s| &s.id),
            supplier.map(|s| &s.code),
            supplier.map(|s| &s.name),
        ],
    )?;
    Ok(())
}

pub(crate) fn delete_draft(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_expenses SET deleted = 1, expense_account_id = NULL, paid_from_id = NULL,
             amount_sen = 0, vat_bp = NULL, reference = '', notes = '', supplier_id = NULL,
             supplier_code = NULL, supplier_name = NULL WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

pub(crate) fn set_status(
    conn: &Connection,
    id: &str,
    status: ExpenseStatus,
    entry_id: &str,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_expenses SET status = ?2, entry_id = ?3 WHERE id = ?1",
        params![id, status, entry_id],
    )?;
    Ok(())
}

pub(crate) fn supplier_references(conn: &Connection, id: &str) -> rusqlite::Result<u32> {
    conn.query_row(
        "SELECT COUNT(*) FROM finance_expenses WHERE supplier_id = ?1 AND deleted = 0",
        [id],
        |row| row.get(0),
    )
}
