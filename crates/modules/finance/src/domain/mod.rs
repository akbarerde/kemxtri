//! Validation and arithmetic for the ledger.

use kemxtri_kernel::message::Message;
use time::{Date, OffsetDateTime, UtcOffset};

use crate::{AccountType, DateRange, FinanceError, NormalBalance};

pub(crate) const MANUAL: &str = "manual";
pub(crate) const OPENING: &str = "opening";
pub(crate) const TRANSFER: &str = "transfer";
pub(crate) const EXPENSE: &str = "expense";

/// Journal line for callers of the Rust posting API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostingLine {
    pub account_id: String,
    pub debit_sen: i64,
    pub credit_sen: i64,
    pub memo: String,
}

impl PostingLine {
    pub fn debit(account_id: String, sen: i64) -> Self {
        Self {
            account_id,
            debit_sen: sen,
            credit_sen: 0,
            memo: String::new(),
        }
    }

    pub fn credit(account_id: String, sen: i64) -> Self {
        Self {
            account_id,
            debit_sen: 0,
            credit_sen: sen,
            memo: String::new(),
        }
    }
}

pub(crate) fn local_year(now_ms: i64, offset_minutes: i32) -> Result<i32, FinanceError> {
    let error = || invalid("utcOffsetMinutes", "error.finance.invalidOffset");
    let seconds = offset_minutes.checked_mul(60).ok_or_else(error)?;
    let offset = UtcOffset::from_whole_seconds(seconds).map_err(|_| error())?;
    let utc = OffsetDateTime::from_unix_timestamp(now_ms.div_euclid(1000)).map_err(|_| error())?;
    Ok(utc.checked_to_offset(offset).ok_or_else(error)?.year())
}

pub(crate) fn date(value: &str) -> Result<(), FinanceError> {
    let ascii_date = value.len() == 10
        && value.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if ascii_date {
        let year = value[..4].parse::<i32>().unwrap_or_default();
        let month = value[5..7].parse::<u8>().unwrap_or_default();
        let day = value[8..].parse::<u8>().unwrap_or_default();
        if year > 0
            && let Ok(month) = month.try_into()
            && Date::from_calendar_date(year, month, day).is_ok()
        {
            return Ok(());
        }
    }
    Err(invalid("date", "error.finance.invalidDate"))
}

pub(crate) fn date_range(range: &DateRange) -> Result<(), FinanceError> {
    if let Some(from) = &range.from {
        date(from)?;
    }
    if let Some(to) = &range.to {
        date(to)?;
    }
    if let (Some(from), Some(to)) = (&range.from, &range.to)
        && from > to
    {
        return Err(invalid("dates", "error.finance.invalidRange"));
    }
    Ok(())
}

pub(crate) fn text<'a>(
    value: &'a str,
    field: &'static str,
    label: &'static str,
    max: usize,
    required: bool,
) -> Result<&'a str, FinanceError> {
    let value = value.trim();
    let key = if value.is_empty() && required {
        "error.finance.required"
    } else if value.chars().count() > max || value.contains(char::from(0)) {
        "error.finance.invalidText"
    } else {
        return Ok(value);
    };
    Err(FinanceError::Invalid {
        field,
        message: Message::new(key)
            .with("field", Message::new(label))
            .with("max", max),
    })
}

pub(crate) fn memo(value: &str) -> Result<&str, FinanceError> {
    text(value, "memo", "error.finance.label.memo", 200, false)
}

pub(crate) fn line_memo(value: &str) -> Result<&str, FinanceError> {
    text(value, "memo", "error.finance.label.lineMemo", 120, false)
}

pub(crate) fn invalid(field: &'static str, key: &'static str) -> FinanceError {
    FinanceError::Invalid {
        field,
        message: Message::new(key),
    }
}

pub(crate) fn sen(value: &str) -> Result<i64, FinanceError> {
    value
        .parse()
        .map_err(|_| invalid("amountSen", "error.finance.invalidMoney"))
}

pub(crate) fn positive(amount: i64) -> Result<i64, FinanceError> {
    if amount > 0 {
        Ok(amount)
    } else {
        Err(invalid("amountSen", "error.finance.positiveAmount"))
    }
}

pub(crate) fn line_amounts(debit: i64, credit: i64) -> Result<(), FinanceError> {
    if (debit > 0 && credit == 0) || (credit > 0 && debit == 0) {
        Ok(())
    } else {
        Err(invalid("lines", "error.finance.oneSide"))
    }
}

pub(crate) fn balanced(lines: &[PostingLine]) -> Result<(), FinanceError> {
    let (mut debit, mut credit) = (0i128, 0i128);
    for line in lines {
        line_amounts(line.debit_sen, line.credit_sen)?;
        debit += i128::from(line.debit_sen);
        credit += i128::from(line.credit_sen);
    }
    if lines.len() < 2 || debit != credit || debit == 0 {
        return Err(invalid("lines", "error.finance.unbalanced"));
    }
    Ok(())
}

pub(crate) fn default_normal(account_type: AccountType) -> NormalBalance {
    match account_type {
        AccountType::Asset | AccountType::Expense => NormalBalance::Debit,
        AccountType::Liability | AccountType::Equity | AccountType::Revenue => {
            NormalBalance::Credit
        }
    }
}

pub(crate) fn signed_balance(value: i128, normal: NormalBalance) -> i128 {
    match normal {
        NormalBalance::Debit => value,
        NormalBalance::Credit => -value,
    }
}

/// Compute VAT and gross using basis points and rounding halves away from zero.
pub(crate) fn expense_amounts(
    amount: i64,
    vat_bp: Option<u32>,
) -> Result<(i64, i64), FinanceError> {
    if amount < 0 {
        return Err(invalid("amountSen", "error.finance.invalidMoney"));
    }
    let rate = vat_bp.unwrap_or_default();
    if rate > 10_000 {
        return Err(invalid("vatBp", "error.finance.invalidVat"));
    }
    let tax = mul_div(amount, i64::from(rate), 10_000);
    let total = i64::try_from(i128::from(amount) + tax)
        .map_err(|_| invalid("amountSen", "error.finance.moneyOverflow"))?;
    Ok((total - amount, total))
}

fn mul_div(a: i64, b: i64, c: i64) -> i128 {
    let product = i128::from(a) * i128::from(b);
    let c = i128::from(c);
    (product + product.signum() * (c / 2)) / c
}
