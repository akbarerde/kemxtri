use ::postgres::Row;
use kemxtri_postgres::{Audit, Tx};

use super::{StoreError, Stored};
use crate::{ExpenseDto, ExpenseInput, ExpenseStatus, ExpenseSupplier, domain::expense_amounts};

const COLUMNS: &str = "id, number, status, date, expense_account_id, paid_from_id,
    amount_sen, vat_bp, supplier_id, supplier_code, supplier_name, reference, notes, entry_id,
    version";

fn read(row: &Row) -> Stored<ExpenseDto> {
    let amount: i64 = row.try_get(6)?;
    let vat_bp = row.try_get::<_, Option<i64>>(7)?.map(|rate| rate as u32);
    let (tax, total) = expense_amounts(amount, vat_bp)
        .map_err(|error| StoreError::Corrupt(format!("expense amount ({error})")))?;
    let supplier = if let Some(id) = row.try_get(8)? {
        Some(ExpenseSupplier {
            id,
            code: row.try_get(9)?,
            name: row.try_get(10)?,
        })
    } else {
        None
    };
    Ok(ExpenseDto {
        id: row.try_get(0)?,
        number: row.try_get(1)?,
        status: row.try_get(2)?,
        date: row.try_get(3)?,
        expense_account_id: row.try_get(4)?,
        paid_from_id: row.try_get(5)?,
        amount_sen: amount.to_string(),
        vat_bp,
        tax_sen: tax.to_string(),
        total_sen: total.to_string(),
        supplier,
        reference: row.try_get(11)?,
        notes: row.try_get(12)?,
        entry_id: row.try_get(13)?,
        version: row.try_get::<_, i64>(14)? as f64,
    })
}

pub(crate) fn list(tx: &Tx<'_>) -> Stored<Vec<ExpenseDto>> {
    tx.query(
        &format!(
            "SELECT {COLUMNS} FROM finance.expenses WHERE NOT deleted
             ORDER BY date COLLATE \"C\" DESC, id COLLATE \"C\" DESC"
        ),
        &[],
    )?
    .iter()
    .map(read)
    .collect()
}

pub(crate) fn find(tx: &Tx<'_>, id: &str) -> Stored<Option<ExpenseDto>> {
    tx.query_opt(
        &format!("SELECT {COLUMNS} FROM finance.expenses WHERE id = $1 AND NOT deleted"),
        &[&id],
    )?
    .as_ref()
    .map(read)
    .transpose()
}

/// Locks the expense's row until the transaction ends.
pub(crate) fn lock(tx: &Tx<'_>, id: &str) -> Stored<()> {
    tx.query_opt(
        "SELECT 1 FROM finance.expenses WHERE id = $1 FOR UPDATE",
        &[&id],
    )?;
    Ok(())
}

pub(crate) fn insert_draft(
    tx: &Tx<'_>,
    audit: &Audit,
    id: &str,
    number: &str,
    date: &str,
) -> Stored<()> {
    tx.execute(
        "INSERT INTO finance.expenses (id, number, date, status, changed_by, changed_at_ms)
         VALUES ($1, $2, $3, 'draft', $4, $5)",
        &[&id, &number, &date, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}

/// Saves a draft; `false` when its version is no longer `expected`.
pub(crate) fn save_draft(
    tx: &Tx<'_>,
    audit: &Audit,
    id: &str,
    input: &ExpenseInput,
    amount: i64,
    supplier: Option<&ExpenseSupplier>,
    expected: Option<i64>,
) -> Stored<bool> {
    let rows = tx.execute(
        "UPDATE finance.expenses SET date = $2, expense_account_id = $3, paid_from_id = $4,
             amount_sen = $5, vat_bp = $6, reference = $7, notes = $8, supplier_id = $9,
             supplier_code = $10, supplier_name = $11, version = version + 1,
             changed_by = $12, changed_at_ms = $13
         WHERE id = $1 AND ($14::BIGINT IS NULL OR version = $14)",
        &[
            &id,
            &input.date,
            &input.expense_account_id,
            &input.paid_from_id,
            &amount,
            &input.vat_bp.map(i64::from),
            &input.reference,
            &input.notes,
            &supplier.map(|s| s.id.as_str()),
            &supplier.map(|s| s.code.as_str()),
            &supplier.map(|s| s.name.as_str()),
            &audit.user_id,
            &audit.at_ms,
            &expected,
        ],
    )?;
    Ok(rows > 0)
}

pub(crate) fn delete_draft(tx: &Tx<'_>, audit: &Audit, id: &str) -> Stored<()> {
    tx.execute(
        "UPDATE finance.expenses SET deleted = TRUE, expense_account_id = NULL, paid_from_id = NULL,
             amount_sen = 0, vat_bp = NULL, reference = '', notes = '', supplier_id = NULL,
             supplier_code = NULL, supplier_name = NULL, version = version + 1,
             changed_by = $2, changed_at_ms = $3 WHERE id = $1",
        &[&id, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}

pub(crate) fn set_status(
    tx: &Tx<'_>,
    audit: &Audit,
    id: &str,
    status: ExpenseStatus,
    entry_id: &str,
) -> Stored<()> {
    tx.execute(
        "UPDATE finance.expenses SET status = $2, entry_id = $3, version = version + 1,
             changed_by = $4, changed_at_ms = $5 WHERE id = $1",
        &[&id, &status, &entry_id, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}

pub(crate) fn supplier_references(tx: &Tx<'_>, id: &str) -> Stored<u32> {
    let count: i64 = tx
        .query_one(
            "SELECT COUNT(*) FROM finance.expenses WHERE supplier_id = $1 AND NOT deleted",
            &[&id],
        )?
        .try_get(0)?;
    Ok(count as u32)
}
