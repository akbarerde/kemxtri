use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    AccountDto, DateRange, OpeningBalanceDto, StatementDto, StatementLineDto, TransferDto,
    domain::signed_balance,
};

pub(crate) fn openings(conn: &Connection) -> rusqlite::Result<HashMap<String, OpeningBalanceDto>> {
    let mut stmt = conn.prepare(
        "SELECT e.source_id, e.date, l.debit_sen, l.credit_sen, a.normal_balance
         FROM finance_entries e JOIN finance_entry_lines l ON l.entry_id = e.id
         JOIN finance_accounts a ON a.id = l.account_id
         WHERE e.source = 'opening' AND e.status = 'posted' AND e.reversal_of IS NULL
           AND l.account_id = e.source_id",
    )?;
    stmt.query_map([], |row| {
        let debit: i64 = row.get(2)?;
        let credit: i64 = row.get(3)?;
        Ok((
            row.get(0)?,
            OpeningBalanceDto {
                date: row.get(1)?,
                amount_sen: signed_balance(i128::from(debit) - i128::from(credit), row.get(4)?)
                    .to_string(),
            },
        ))
    })?
    .collect()
}

pub(crate) fn current_opening(conn: &Connection, id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT id FROM finance_entries
         WHERE source = 'opening' AND source_id = ?1 AND status = 'posted' AND reversal_of IS NULL",
        [id],
        |row| row.get(0),
    )
    .optional()
}

const TRANSFER_COLUMNS: &str =
    "id, number, date, from_account_id, to_account_id, amount_sen, memo, entry_id, status";

fn read_transfer(row: &Row<'_>) -> rusqlite::Result<TransferDto> {
    Ok(TransferDto {
        id: row.get(0)?,
        number: row.get(1)?,
        date: row.get(2)?,
        from_account_id: row.get(3)?,
        to_account_id: row.get(4)?,
        amount_sen: row.get::<_, i64>(5)?.to_string(),
        memo: row.get(6)?,
        entry_id: row.get(7)?,
        status: row.get(8)?,
    })
}

pub(crate) fn transfers(conn: &Connection) -> rusqlite::Result<Vec<TransferDto>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {TRANSFER_COLUMNS} FROM finance_transfers ORDER BY date DESC, id DESC"
    ))?;
    stmt.query_map([], read_transfer)?.collect()
}

pub(crate) fn transfer(conn: &Connection, id: &str) -> rusqlite::Result<Option<TransferDto>> {
    conn.query_row(
        &format!("SELECT {TRANSFER_COLUMNS} FROM finance_transfers WHERE id = ?1"),
        [id],
        read_transfer,
    )
    .optional()
}

pub(crate) fn insert_transfer(
    conn: &Connection,
    transfer: &TransferDto,
    amount: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO finance_transfers (id, number, date, from_account_id, to_account_id, amount_sen,
             memo, entry_id, status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            transfer.id, transfer.number, transfer.date, transfer.from_account_id,
            transfer.to_account_id, amount, transfer.memo, transfer.entry_id, transfer.status,
        ],
    )?;
    Ok(())
}

pub(crate) fn void_transfer(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_transfers SET status = 'void' WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

pub(crate) fn statement(
    conn: &Connection,
    mut account: AccountDto,
    dates: &DateRange,
) -> rusqlite::Result<StatementDto> {
    let mut stmt = conn.prepare(
        "SELECT entry_id, number, date, CASE WHEN memo = '' THEN entry_memo ELSE memo END,
                debit_sen, credit_sen
         FROM finance_posted_lines WHERE account_id = ?1 ORDER BY date, entry_id, position",
    )?;
    let mut rows = stmt.query([&account.id])?;
    let mut balance = 0i128;
    let mut brought_forward = 0i128;
    let mut closing = 0i128;
    let mut lines = Vec::new();
    while let Some(row) = rows.next()? {
        let on_date: String = row.get(2)?;
        let debit: i64 = row.get(4)?;
        let credit: i64 = row.get(5)?;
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
            entry_id: row.get(0)?,
            number: row.get(1)?,
            date: on_date,
            memo: row.get(3)?,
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
