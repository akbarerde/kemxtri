use std::collections::HashMap;

use ::postgres::Row;
use kemxtri_postgres::{Audit, Tx};

use super::Stored;
use crate::{AccountDto, AccountInput, AccountRole, AccountTotal, domain::signed_balance};

const SELECT: &str = "SELECT a.id, a.code, a.name, a.account_type, a.normal_balance,
    a.parent_id, a.cash_bank, a.active, a.role,
    EXISTS(SELECT 1 FROM finance.accounts WHERE parent_id = a.id),
    EXISTS(SELECT 1 FROM finance.posted_lines WHERE account_id = a.id),
    a.version
    FROM finance.accounts a";

fn read(row: &Row) -> Stored<AccountDto> {
    Ok(AccountDto {
        id: row.try_get(0)?,
        code: row.try_get(1)?,
        name: row.try_get(2)?,
        account_type: row.try_get(3)?,
        normal_balance: row.try_get(4)?,
        parent_id: row.try_get(5)?,
        cash_bank: row.try_get(6)?,
        active: row.try_get(7)?,
        role: row.try_get(8)?,
        has_children: row.try_get(9)?,
        has_postings: row.try_get(10)?,
        balance_sen: "0".into(),
        version: row.try_get::<_, i64>(11)? as f64,
    })
}

fn chart(tx: &Tx<'_>) -> Stored<Vec<AccountDto>> {
    tx.query(&format!("{SELECT} ORDER BY a.code_key COLLATE \"C\""), &[])?
        .iter()
        .map(read)
        .collect()
}

pub(crate) fn list(tx: &Tx<'_>) -> Stored<Vec<AccountDto>> {
    let mut accounts = chart(tx)?;
    let mut balances: HashMap<String, i128> = HashMap::new();
    for row in tx.query(
        "SELECT account_id, debit_sen, credit_sen FROM finance.posted_lines",
        &[],
    )? {
        let debit: i64 = row.try_get(1)?;
        let credit: i64 = row.try_get(2)?;
        *balances.entry(row.try_get(0)?).or_default() += i128::from(debit) - i128::from(credit);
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

pub(crate) fn totals(tx: &Tx<'_>, from: Option<&str>, to: &str) -> Stored<Vec<AccountTotal>> {
    let by_account = tx
        .query(
            "SELECT account_id, SUM(debit_sen)::BIGINT, SUM(credit_sen)::BIGINT
             FROM finance.posted_lines
             WHERE ($1::TEXT IS NULL OR date >= $1::TEXT) AND date <= $2
             GROUP BY account_id",
            &[&from, &to],
        )?
        .iter()
        .map(|row| {
            Ok((
                row.try_get::<_, String>(0)?,
                (row.try_get::<_, i64>(1)?, row.try_get::<_, i64>(2)?),
            ))
        })
        .collect::<Stored<HashMap<_, _>>>()?;
    Ok(chart(tx)?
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

pub(crate) fn find(tx: &Tx<'_>, id: &str) -> Stored<Option<AccountDto>> {
    tx.query_opt(&format!("{SELECT} WHERE a.id = $1"), &[&id])?
        .as_ref()
        .map(read)
        .transpose()
}

/// Locks the account's row until the transaction ends.
pub(crate) fn lock(tx: &Tx<'_>, id: &str) -> Stored<()> {
    tx.query_opt(
        "SELECT 1 FROM finance.accounts WHERE id = $1 FOR UPDATE",
        &[&id],
    )?;
    Ok(())
}

pub(crate) fn balance(tx: &Tx<'_>, account: &AccountDto) -> Stored<String> {
    Ok(signed_balance(net_debits(tx, &account.id)?, account.normal_balance).to_string())
}

pub(crate) fn net_debits(tx: &Tx<'_>, id: &str) -> Stored<i128> {
    let mut balance = 0i128;
    for row in tx.query(
        "SELECT debit_sen, credit_sen FROM finance.posted_lines WHERE account_id = $1",
        &[&id],
    )? {
        let debit: i64 = row.try_get(0)?;
        let credit: i64 = row.try_get(1)?;
        balance += i128::from(debit) - i128::from(credit);
    }
    Ok(balance)
}

pub(crate) fn for_role(tx: &Tx<'_>, role: AccountRole) -> Stored<Option<String>> {
    tx.query_opt("SELECT id FROM finance.accounts WHERE role = $1", &[&role])?
        .map(|row| Ok(row.try_get(0)?))
        .transpose()
}

pub(crate) fn id_by_code(tx: &Tx<'_>, code_key: &str) -> Stored<Option<String>> {
    tx.query_opt(
        "SELECT id FROM finance.accounts WHERE code_key = $1",
        &[&code_key],
    )?
    .map(|row| Ok(row.try_get(0)?))
    .transpose()
}

/// Inserts or updates an account. An update bumps the version and, when
/// `expected` is set, only matches that version; `false` means no match.
pub(crate) fn write(
    tx: &Tx<'_>,
    audit: &Audit,
    id: &str,
    input: &AccountInput,
    expected: Option<i64>,
) -> Stored<bool> {
    let rows = tx.execute(
        "INSERT INTO finance.accounts (id, code, code_key, name, account_type, normal_balance,
             parent_id, cash_bank, changed_by, changed_at_ms)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (id) DO UPDATE SET code = EXCLUDED.code, code_key = EXCLUDED.code_key,
             name = EXCLUDED.name, account_type = EXCLUDED.account_type,
             normal_balance = EXCLUDED.normal_balance, parent_id = EXCLUDED.parent_id,
             cash_bank = EXCLUDED.cash_bank, version = accounts.version + 1,
             changed_by = EXCLUDED.changed_by, changed_at_ms = EXCLUDED.changed_at_ms
         WHERE $11::BIGINT IS NULL OR accounts.version = $11",
        &[
            &id,
            &input.code,
            &input.code.to_lowercase(),
            &input.name,
            &input.account_type,
            &input.normal_balance,
            &input.parent_id,
            &input.cash_bank,
            &audit.user_id,
            &audit.at_ms,
            &expected,
        ],
    )?;
    Ok(rows > 0)
}

pub(crate) fn set_active(tx: &Tx<'_>, audit: &Audit, id: &str, active: bool) -> Stored<()> {
    tx.execute(
        "UPDATE finance.accounts SET active = $2, version = version + 1,
             changed_by = $3, changed_at_ms = $4 WHERE id = $1",
        &[&id, &active, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}

pub(crate) fn delete(tx: &Tx<'_>, id: &str) -> Stored<()> {
    tx.execute("DELETE FROM finance.accounts WHERE id = $1", &[&id])?;
    Ok(())
}
