use std::collections::HashMap;

use ::postgres::Row;
use kemxtri_postgres::{Audit, Tx};

use super::Stored;
use crate::{
    AccountDto, DateRange, NormalBalance, OpeningBalanceDto, StatementDto, StatementLineDto,
    TransferDto, domain::signed_balance,
};

pub(crate) fn openings(tx: &Tx<'_>) -> Stored<HashMap<String, OpeningBalanceDto>> {
    tx.query(
        "SELECT e.source_id, e.date, l.debit_sen, l.credit_sen, a.normal_balance
         FROM finance.entries e JOIN finance.entry_lines l ON l.entry_id = e.id
         JOIN finance.accounts a ON a.id = l.account_id
         WHERE e.source = 'opening' AND e.status = 'posted' AND e.reversal_of IS NULL
           AND l.account_id = e.source_id",
        &[],
    )?
    .iter()
    .map(|row| {
        let debit: i64 = row.try_get(2)?;
        let credit: i64 = row.try_get(3)?;
        let normal: NormalBalance = row.try_get(4)?;
        Ok((
            row.try_get(0)?,
            OpeningBalanceDto {
                date: row.try_get(1)?,
                amount_sen: signed_balance(i128::from(debit) - i128::from(credit), normal)
                    .to_string(),
            },
        ))
    })
    .collect()
}

pub(crate) fn current_opening(tx: &Tx<'_>, id: &str) -> Stored<Option<String>> {
    tx.query_opt(
        "SELECT id FROM finance.entries
         WHERE source = 'opening' AND source_id = $1 AND status = 'posted' AND reversal_of IS NULL",
        &[&id],
    )?
    .map(|row| Ok(row.try_get(0)?))
    .transpose()
}

const TRANSFER_COLUMNS: &str =
    "id, number, date, from_account_id, to_account_id, amount_sen, memo, entry_id, status";

fn read_transfer(row: &Row) -> Stored<TransferDto> {
    Ok(TransferDto {
        id: row.try_get(0)?,
        number: row.try_get(1)?,
        date: row.try_get(2)?,
        from_account_id: row.try_get(3)?,
        to_account_id: row.try_get(4)?,
        amount_sen: row.try_get::<_, i64>(5)?.to_string(),
        memo: row.try_get(6)?,
        entry_id: row.try_get(7)?,
        status: row.try_get(8)?,
    })
}

pub(crate) fn transfers(tx: &Tx<'_>) -> Stored<Vec<TransferDto>> {
    tx.query(
        &format!(
            "SELECT {TRANSFER_COLUMNS} FROM finance.transfers
             ORDER BY date COLLATE \"C\" DESC, id COLLATE \"C\" DESC"
        ),
        &[],
    )?
    .iter()
    .map(read_transfer)
    .collect()
}

pub(crate) fn transfer(tx: &Tx<'_>, id: &str) -> Stored<Option<TransferDto>> {
    tx.query_opt(
        &format!("SELECT {TRANSFER_COLUMNS} FROM finance.transfers WHERE id = $1"),
        &[&id],
    )?
    .as_ref()
    .map(read_transfer)
    .transpose()
}

/// Locks the transfer's row until the transaction ends.
pub(crate) fn lock_transfer(tx: &Tx<'_>, id: &str) -> Stored<()> {
    tx.query_opt(
        "SELECT 1 FROM finance.transfers WHERE id = $1 FOR UPDATE",
        &[&id],
    )?;
    Ok(())
}

pub(crate) fn insert_transfer(
    tx: &Tx<'_>,
    audit: &Audit,
    transfer: &TransferDto,
    amount: i64,
) -> Stored<()> {
    tx.execute(
        "INSERT INTO finance.transfers (id, number, date, from_account_id, to_account_id,
             amount_sen, memo, entry_id, status, changed_by, changed_at_ms)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        &[
            &transfer.id,
            &transfer.number,
            &transfer.date,
            &transfer.from_account_id,
            &transfer.to_account_id,
            &amount,
            &transfer.memo,
            &transfer.entry_id,
            &transfer.status,
            &audit.user_id,
            &audit.at_ms,
        ],
    )?;
    Ok(())
}

pub(crate) fn void_transfer(tx: &Tx<'_>, audit: &Audit, id: &str) -> Stored<()> {
    tx.execute(
        "UPDATE finance.transfers SET status = 'void', changed_by = $2, changed_at_ms = $3
         WHERE id = $1",
        &[&id, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}

pub(crate) fn statement(
    tx: &Tx<'_>,
    mut account: AccountDto,
    dates: &DateRange,
) -> Stored<StatementDto> {
    let mut balance = 0i128;
    let mut brought_forward = 0i128;
    let mut closing = 0i128;
    let mut lines = Vec::new();
    for row in tx.query(
        "SELECT entry_id, number, date, CASE WHEN memo = '' THEN entry_memo ELSE memo END,
                debit_sen, credit_sen
         FROM finance.posted_lines WHERE account_id = $1
         ORDER BY date COLLATE \"C\", entry_id COLLATE \"C\", position",
        &[&account.id],
    )? {
        let on_date: String = row.try_get(2)?;
        let debit: i64 = row.try_get(4)?;
        let credit: i64 = row.try_get(5)?;
        balance += signed_balance(
            i128::from(debit) - i128::from(credit),
            account.normal_balance,
        );
        if dates.to.as_ref().is_some_and(|to| &on_date > to) {
            continue;
        }
        closing = balance;
        if dates.from.as_ref().is_some_and(|from| &on_date < from) {
            brought_forward = balance;
            continue;
        }
        lines.push(StatementLineDto {
            entry_id: row.try_get(0)?,
            number: row.try_get(1)?,
            date: on_date,
            memo: row.try_get(3)?,
            debit_sen: debit.to_string(),
            credit_sen: credit.to_string(),
            balance_sen: balance.to_string(),
        });
    }
    account.balance_sen = balance.to_string();
    Ok(StatementDto {
        account,
        brought_forward_sen: brought_forward.to_string(),
        closing_sen: closing.to_string(),
        lines,
    })
}
