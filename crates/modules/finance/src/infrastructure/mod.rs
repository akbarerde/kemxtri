pub(crate) mod accounts;
pub(crate) mod cash_bank;
pub(crate) mod expenses;
pub(crate) mod journal;
pub(crate) mod migrations;

use rusqlite::{
    Connection, ToSql,
    types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef},
};

use crate::{
    AccountRole, AccountType, EntryStatus, ExpenseStatus, FinanceError, NormalBalance,
    TransferStatus,
};

pub(crate) fn atomically<T>(
    conn: &Connection,
    operation: impl FnOnce() -> Result<T, FinanceError>,
) -> Result<T, FinanceError> {
    conn.execute_batch("SAVEPOINT finance_op")?;
    let result = operation().and_then(|value| {
        conn.execute_batch("RELEASE finance_op")?;
        Ok(value)
    });
    if result.is_err() {
        let _ = conn.execute_batch("ROLLBACK TO finance_op; RELEASE finance_op");
    }
    result
}

macro_rules! sqlite_enum {
    ($name:ident { $($variant:ident => $key:literal),+ $(,)? }) => {
        impl ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
                Ok(ToSqlOutput::Borrowed(ValueRef::Text(match self {
                    $(Self::$variant => $key.as_bytes()),+
                })))
            }
        }

        impl FromSql for $name {
            fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
                match value.as_str()? {
                    $($key => Ok(Self::$variant),)+
                    _ => Err(FromSqlError::InvalidType),
                }
            }
        }
    };
}

sqlite_enum!(AccountType {
    Asset => "asset",
    Liability => "liability",
    Equity => "equity",
    Revenue => "revenue",
    Expense => "expense",
});
sqlite_enum!(NormalBalance { Debit => "debit", Credit => "credit" });
sqlite_enum!(AccountRole {
    Cash => "cash",
    Bank => "bank",
    Receivable => "receivable",
    Inventory => "inventory",
    VatIn => "vat_in",
    Payable => "payable",
    UnbilledPayable => "unbilled_payable",
    VatOut => "vat_out",
    OwnerEquity => "owner_equity",
    RetainedEarnings => "retained_earnings",
    OpeningBalance => "opening_balance",
    Sales => "sales",
    Cogs => "cogs",
});
sqlite_enum!(EntryStatus { Draft => "draft", Posted => "posted", Reversed => "reversed" });
sqlite_enum!(ExpenseStatus { Draft => "draft", Posted => "posted", Void => "void" });
sqlite_enum!(TransferStatus { Posted => "posted", Void => "void" });
