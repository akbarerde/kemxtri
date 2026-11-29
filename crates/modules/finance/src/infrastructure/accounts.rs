use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{AccountDto, AccountInput, AccountRole, AccountTotal, domain::signed_balance};

const SELECT: &str = "SELECT a.id, a.code, a.name, a.account_type, a.normal_balance,
    a.parent_id, a.cash_bank, a.active, a.role,
    EXISTS(SELECT 1 FROM finance_accounts WHERE parent_id = a.id),
    EXISTS(SELECT 1 FROM finance_posted_lines WHERE account_id = a.id)
    FROM finance_accounts a";

fn read(row: &Row<'_>) -> rusqlite::Result<AccountDto> {
    Ok(AccountDto {
        id: row.get(0)?,
        code: row.get(1)?,
        name: row.get(2)?,
        account_type: row.get(3)?,
        normal_balance: row.get(4)?,
        parent_id: row.get(5)?,
        cash_bank: row.get(6)?,
        active: row.get(7)?,
        role: row.get(8)?,
        has_children: row.get(9)?,
        has_postings: row.get(10)?,
        balance_sen: "0".into(),
    })
}

fn chart(conn: &Connection) -> rusqlite::Result<Vec<AccountDto>> {
    let mut stmt = conn.prepare(&format!("{SELECT} ORDER BY a.code_key"))?;
    stmt.query_map([], read)?.collect()
}

pub(crate) fn list(conn: &Connection) -> rusqlite::Result<Vec<AccountDto>> {
    let mut accounts = chart(conn)?;
    let mut stmt =
        conn.prepare("SELECT account_id, debit_sen, credit_sen FROM finance_posted_lines")?;
    let mut rows = stmt.query([])?;
    let mut balances: HashMap<String, i128> = HashMap::new();
    while let Some(row) = rows.next()? {
        let debit: i64 = row.get(1)?;
        let credit: i64 = row.get(2)?;
        *balances.entry(row.get(0)?).or_default() += i128::from(debit) - i128::from(credit);
    }
    for account in &mut accounts {
        account.balance_sen = signed_balance(
            balances.get(&account.id).copied().unwrap_or_default(),
            account.normal_balance,
        )
        .to_string();
    }
    Ok(accounts)
}

pub(crate) fn totals(
    conn: &Connection,
    from: Option<&str>,
    to: &str,
) -> rusqlite::Result<Vec<AccountTotal>> {
    let mut stmt = conn.prepare(
        "SELECT account_id, SUM(debit_sen), SUM(credit_sen)
         FROM finance_posted_lines WHERE (?1 IS NULL OR date >= ?1) AND date <= ?2
         GROUP BY account_id",
    )?;
    let by_account = stmt
        .query_map(params![from, to], |row| {
            Ok((row.get::<_, String>(0)?, (row.get(1)?, row.get(2)?)))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(chart(conn)?
        .into_iter()
        .map(|mut account| {
            let (debit_sen, credit_sen) = by_account.get(&account.id).copied().unwrap_or_default();
            account.balance_sen = signed_balance(
                i128::from(debit_sen) - i128::from(credit_sen),
                account.normal_balance,
            )
            .to_string();
            AccountTotal {
                account,
                debit_sen,
                credit_sen,
            }
        })
        .collect())
}

pub(crate) fn find(conn: &Connection, id: &str) -> rusqlite::Result<Option<AccountDto>> {
    conn.query_row(&format!("{SELECT} WHERE a.id = ?1"), [id], read)
        .optional()
}

pub(crate) fn balance(conn: &Connection, account: &AccountDto) -> rusqlite::Result<String> {
    Ok(signed_balance(net_debits(conn, &account.id)?, account.normal_balance).to_string())
}

pub(crate) fn net_debits(conn: &Connection, id: &str) -> rusqlite::Result<i128> {
    let mut stmt = conn
        .prepare("SELECT debit_sen, credit_sen FROM finance_posted_lines WHERE account_id = ?1")?;
    let mut rows = stmt.query([id])?;
    let mut balance = 0i128;
    while let Some(row) = rows.next()? {
        let debit: i64 = row.get(0)?;
        let credit: i64 = row.get(1)?;
        balance += i128::from(debit) - i128::from(credit);
    }
    Ok(balance)
}

pub(crate) fn for_role(conn: &Connection, role: AccountRole) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT id FROM finance_accounts WHERE role = ?1",
        [role],
        |r| r.get(0),
    )
    .optional()
}

pub(crate) fn id_by_code(conn: &Connection, code_key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT id FROM finance_accounts WHERE code_key = ?1",
        [code_key],
        |r| r.get(0),
    )
    .optional()
}

pub(crate) fn write(conn: &Connection, id: &str, input: &AccountInput) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO finance_accounts (id, code, code_key, name, account_type, normal_balance,
             parent_id, cash_bank) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (id) DO UPDATE SET code = excluded.code, code_key = excluded.code_key,
             name = excluded.name, account_type = excluded.account_type,
             normal_balance = excluded.normal_balance, parent_id = excluded.parent_id,
             cash_bank = excluded.cash_bank",
        params![
            id,
            input.code,
            input.code.to_lowercase(),
            input.name,
            input.account_type,
            input.normal_balance,
            input.parent_id,
            input.cash_bank,
        ],
    )?;
    Ok(())
}

pub(crate) fn set_active(conn: &Connection, id: &str, active: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_accounts SET active = ?2 WHERE id = ?1",
        params![id, active],
    )?;
    Ok(())
}

pub(crate) fn delete(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM finance_accounts WHERE id = ?1", [id])?;
    Ok(())
}
