use kemxtri_postgres::{Audit, Tx};
use rusqlite::Connection;

use super::{
    ImportCount, ImportError,
    copy::{Column, Kind::*, Table, col, copy_table},
};

// The migration seeds the standard chart (`changed_by = 'system'`); a database
// holding anything else is not empty. The import replaces the seeded chart
// with Console's own, which started from the same seed.
pub(super) const TABLES: &[(&str, &str)] = &[
    ("finance.accounts", "changed_by <> 'system'"),
    ("finance.entries", "TRUE"),
    ("finance.entry_lines", "TRUE"),
    ("finance.transfers", "TRUE"),
    ("finance.expenses", "TRUE"),
];

/// Parents before their sub-accounts, whatever the depth of the chart.
const ACCOUNT_ORDER: &str = "(WITH RECURSIVE depth(id, level) AS (
        SELECT id, 0 FROM finance_accounts WHERE parent_id IS NULL
        UNION ALL
        SELECT a.id, depth.level + 1 FROM finance_accounts a JOIN depth ON a.parent_id = depth.id
    ) SELECT level FROM depth WHERE depth.id = finance_accounts.id), code_key";

pub(super) fn import_finance(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
) -> Result<ImportCount, ImportError> {
    tx.execute(
        "DELETE FROM finance.accounts WHERE changed_by = 'system'",
        &[],
    )?;
    let copy = |src_table: &str, dst: &str, columns: Vec<Column>, order_by: &str| {
        copy_table(
            src,
            tx,
            audit,
            &Table::new(src_table, dst, &columns, order_by),
        )
    };
    let accounts = copy(
        "finance_accounts",
        "finance.accounts",
        vec![
            col("id", Text),
            col("code", Text),
            col("code_key", Text),
            col("name", Text),
            col("account_type", Text),
            col("normal_balance", Text),
            col("parent_id", Text),
            col("cash_bank", Bool),
            col("active", Bool),
            col("role", Text),
        ],
        ACCOUNT_ORDER,
    )?;
    // Originals before the reversals that point at them.
    let entries = copy(
        "finance_entries",
        "finance.entries",
        vec![
            col("id", Text),
            col("number", Text),
            col("date", Text),
            col("memo", Text),
            col("source", Text),
            col("source_id", Text),
            col("status", Text),
            col("reversal_of", Text),
            col("deleted", Bool),
        ],
        "reversal_of IS NOT NULL, number",
    )?;
    let entry_lines = copy(
        "finance_entry_lines",
        "finance.entry_lines",
        vec![
            col("entry_id", Text),
            col("position", Int),
            col("account_id", Text),
            col("debit_sen", Int),
            col("credit_sen", Int),
            col("memo", Text),
        ],
        "entry_id, position",
    )?;
    let transfers = copy(
        "finance_transfers",
        "finance.transfers",
        vec![
            col("id", Text),
            col("number", Text),
            col("date", Text),
            col("from_account_id", Text),
            col("to_account_id", Text),
            col("amount_sen", Int),
            col("memo", Text),
            col("entry_id", Text),
            col("status", Text),
        ],
        "date, id",
    )?;
    let expenses = copy(
        "finance_expenses",
        "finance.expenses",
        vec![
            col("id", Text),
            col("number", Text),
            col("date", Text),
            col("expense_account_id", Text),
            col("paid_from_id", Text),
            col("amount_sen", Int),
            col("vat_bp", Int),
            col("supplier_id", Text),
            col("supplier_code", Text),
            col("supplier_name", Text),
            col("reference", Text),
            col("notes", Text),
            col("entry_id", Text),
            col("status", Text),
            col("deleted", Bool),
        ],
        "date, id",
    )?;
    Ok(ImportCount {
        module: "finance",
        tables: vec![
            ("accounts", accounts),
            ("entries", entries),
            ("entry_lines", entry_lines),
            ("transfers", transfers),
            ("expenses", expenses),
        ],
        skipped: Vec::new(),
    })
}
