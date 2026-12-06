pub(crate) mod accounts;
pub(crate) mod cash_bank;
pub(crate) mod expenses;
pub(crate) mod journal;
pub(crate) mod migrations;

use ::postgres::types::{FromSql, IsNull, ToSql, Type, to_sql_checked};
use bytes::BytesMut;

use crate::{
    AccountRole, AccountType, EntryStatus, ExpenseStatus, FinanceError, NormalBalance,
    TransferStatus,
};

/// Why a storage call failed.
#[derive(Debug)]
pub(crate) enum StoreError {
    Postgres(::postgres::Error),
    /// A stored value no longer passes its rules.
    Corrupt(String),
}

impl From<::postgres::Error> for StoreError {
    fn from(error: ::postgres::Error) -> Self {
        Self::Postgres(error)
    }
}

pub(crate) type Stored<T> = Result<T, StoreError>;

macro_rules! text_enum {
    ($name:ident { $($variant:ident => $key:literal),+ $(,)? }) => {
        impl ToSql for $name {
            fn to_sql(
                &self,
                ty: &Type,
                out: &mut BytesMut,
            ) -> Result<IsNull, Box<dyn std::error::Error + Sync + Send>> {
                let key: &str = match self {
                    $(Self::$variant => $key),+
                };
                key.to_sql(ty, out)
            }

            fn accepts(ty: &Type) -> bool {
                <&str as ToSql>::accepts(ty)
            }

            to_sql_checked!();
        }

        impl<'a> FromSql<'a> for $name {
            fn from_sql(
                ty: &Type,
                raw: &'a [u8],
            ) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
                match <&str as FromSql>::from_sql(ty, raw)? {
                    $($key => Ok(Self::$variant),)+
                    other => Err(format!(concat!("Unknown ", stringify!($name), ": {}"), other).into()),
                }
            }

            fn accepts(ty: &Type) -> bool {
                <&str as FromSql>::accepts(ty)
            }
        }
    };
}

text_enum!(AccountType {
    Asset => "asset",
    Liability => "liability",
    Equity => "equity",
    Revenue => "revenue",
    Expense => "expense",
});
text_enum!(NormalBalance { Debit => "debit", Credit => "credit" });
text_enum!(AccountRole {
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
text_enum!(EntryStatus { Draft => "draft", Posted => "posted", Reversed => "reversed" });
text_enum!(ExpenseStatus { Draft => "draft", Posted => "posted", Void => "void" });
text_enum!(TransferStatus { Posted => "posted", Void => "void" });

impl From<StoreError> for FinanceError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Postgres(error) => error.into(),
            StoreError::Corrupt(what) => Self::Storage(format!("Stored {what} breaks its rules.")),
        }
    }
}
