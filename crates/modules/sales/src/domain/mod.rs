//! Date, amount and document identity rules shared by the Sales use cases.

use kemxtri_kernel::message::Message;
use time::{Date, Duration, Month, OffsetDateTime, UtcOffset};

use crate::{PaymentMethod, SalesError, SalesStatus, application::error::invalid};

pub(crate) const QUANTITY_MAX: u32 = 1_000_000;
const BASIS_POINTS: u32 = 10_000;
const DEFAULT_VALIDITY_DAYS: u32 = 14;
// At this limit (Rp 10 trillion), f64 Rupiah still distinguishes every sen.
const MAX_SEN: i64 = 1_000_000_000_000_000;

kemxtri_kernel::define_id!(SalesId);

#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct Amounts {
    pub subtotal: i64,
    pub tax: i64,
    pub total: i64,
}

pub(crate) fn rupiah(sen: i64) -> f64 {
    sen as f64 / 100.0
}

pub(crate) fn money(value: f64, field: &'static str) -> Result<i64, SalesError> {
    let sen = (value * 100.0).round() as i64;
    // IPC supplies binary floating point, which can vary by an ULP on decoding.
    if !value.is_finite()
        || value < 0.0
        || sen > MAX_SEN
        || (value - rupiah(sen)).abs() > value * f64::EPSILON
    {
        return Err(invalid(field, "error.sales.money"));
    }
    Ok(sen)
}

fn mul_div(amount: i128, numerator: u32, denominator: u32) -> i64 {
    let product = amount * i128::from(numerator);
    let divisor = i128::from(denominator);
    let rounded = (product + product.signum() * (divisor / 2)) / divisor;
    i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX })
}

pub(crate) fn line_amount(qty: u32, price_sen: i64, discount_bp: u32) -> i64 {
    mul_div(
        i128::from(qty) * i128::from(price_sen),
        BASIS_POINTS - discount_bp,
        BASIS_POINTS,
    )
}

pub(crate) fn totals(
    lines: impl Iterator<Item = i64>,
    tax_rate_bp: Option<u32>,
) -> Result<Amounts, SalesError> {
    let subtotal: i128 = lines.map(i128::from).sum();
    let tax = mul_div(subtotal, tax_rate_bp.unwrap_or(0), BASIS_POINTS);
    let total = subtotal + i128::from(tax);
    if total > i128::from(MAX_SEN) {
        return Err(invalid("lines", "error.sales.totalTooLarge"));
    }
    Ok(Amounts {
        subtotal: subtotal as i64,
        tax,
        total: total as i64,
    })
}

pub(crate) fn check_rate(value: u32, field: &'static str) -> Result<(), SalesError> {
    if value > BASIS_POINTS {
        return Err(invalid(field, "error.sales.rate"));
    }
    Ok(())
}

pub(crate) fn text(
    value: &str,
    field: &'static str,
    label: &'static str,
    min: usize,
    max: usize,
) -> Result<String, SalesError> {
    let value = value.trim();
    let length = value.chars().count();
    if length < min {
        return Err(SalesError::Invalid {
            field,
            message: Message::new("error.required").with("field", Message::new(label)),
        });
    }
    if value.contains(char::from(0)) {
        return Err(SalesError::Invalid {
            field,
            message: Message::new("error.sales.invalidText").with("field", Message::new(label)),
        });
    }
    if length > max {
        return Err(SalesError::Invalid {
            field,
            message: Message::new("error.tooLong")
                .with("field", Message::new(label))
                .with("max", max),
        });
    }
    Ok(value.to_owned())
}

pub(crate) fn next_number(prefix: &str, year: i32, existing: i64) -> String {
    format!("{prefix}-{year:04}-{:04}", existing + 1)
}

fn date_value(value: &str, field: &'static str) -> Result<Date, SalesError> {
    let bad = || invalid(field, "error.sales.date");
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || ![&bytes[..4], &bytes[5..7], &bytes[8..]]
            .into_iter()
            .flatten()
            .all(u8::is_ascii_digit)
    {
        return Err(bad());
    }
    let year: i32 = value[..4].parse().map_err(|_| bad())?;
    let month: u8 = value[5..7].parse().map_err(|_| bad())?;
    let day: u8 = value[8..].parse().map_err(|_| bad())?;
    if year == 0 {
        return Err(bad());
    }
    Date::from_calendar_date(year, Month::try_from(month).map_err(|_| bad())?, day)
        .map_err(|_| bad())
}

pub(crate) fn parse_date(value: &str, field: &'static str) -> Result<(i32, u32, u32), SalesError> {
    let (year, month, day) = date_value(value, field)?.to_calendar_date();
    Ok((year, u32::from(u8::from(month)), u32::from(day)))
}

fn add_days(value: &str, days: u32, field: &'static str) -> Result<String, SalesError> {
    let date = date_value(value, field)?
        .checked_add(Duration::days(i64::from(days)))
        .ok_or_else(|| invalid(field, "error.sales.date"))?;
    Ok(date.to_string())
}

/// Refuses a date (valid until, due) before the document's own date. Both
/// are already-validated `YYYY-MM-DD`, so text order is date order.
pub(crate) fn not_before(value: &str, date: &str, field: &'static str) -> Result<(), SalesError> {
    if value < date {
        return Err(invalid(field, "error.sales.dateBeforeDocument"));
    }
    Ok(())
}

pub(crate) fn valid_until(date: &str) -> Result<String, SalesError> {
    add_days(date, DEFAULT_VALIDITY_DAYS, "validUntil")
}

pub(crate) fn due_date(date: &str, terms: u32) -> Result<String, SalesError> {
    add_days(date, terms, "dueDate")
}

/// Local calendar date for the same offset used in Stock Opname numbering.
pub fn local_date(unix_ms: i64, utc_offset_minutes: i32) -> Result<String, SalesError> {
    let bad = || invalid("date", "error.sales.date");
    let seconds = utc_offset_minutes.checked_mul(60).ok_or_else(bad)?;
    let offset = UtcOffset::from_whole_seconds(seconds).map_err(|_| bad())?;
    let date = OffsetDateTime::from_unix_timestamp(unix_ms.div_euclid(1000))
        .ok()
        .and_then(|utc| utc.checked_to_offset(offset))
        .ok_or_else(bad)?;
    Ok(date.date().to_string())
}

macro_rules! storage_keys {
    ($name:ident { $($variant:ident => $key:literal);+ $(;)? } $(, $message_method:ident, $prefix:literal)?) => {
        impl $name {
            pub(crate) const fn key(self) -> &'static str {
                match self { $(Self::$variant => $key),+ }
            }

            pub(crate) fn from_key(key: &str) -> Option<Self> {
                match key { $($key => Some(Self::$variant),)+ _ => None }
            }

        }
        storage_keys!(@messages $name { $($variant => $key);+ } $(, $message_method, $prefix)?);
    };
    (@messages $name:ident { $($variant:ident => $key:literal);+ }) => {};
    (@messages $name:ident { $($variant:ident => $key:literal);+ }, $method:ident, $prefix:literal) => {
        impl $name {
            pub(crate) const fn $method(self) -> &'static str {
                match self { $(Self::$variant => concat!($prefix, $key)),+ }
            }
        }
    };
}

storage_keys!(SalesStatus {
    Draft => "draft";
    Sent => "sent";
    Accepted => "accepted";
    Rejected => "rejected";
    Confirmed => "confirmed";
    Closed => "closed";
    Cancelled => "cancelled";
    Delivered => "delivered";
    Issued => "issued";
    Recorded => "recorded";
    Void => "void";
}, message_key, "error.sales.status.");

storage_keys!(PaymentMethod { Cash => "cash"; Transfer => "transfer"; Other => "other" });
