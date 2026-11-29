//! Pure date, quantity and document amount rules.

use kemxtri_kernel::message::Message;
use time::{Date, Duration, Month, OffsetDateTime};

use crate::PurchasingError;
use crate::application::dto::{BillPaymentStatus, PurchaseAmountsDto};

const MAX_SEN: i64 = 1_000_000_000_000_000;
const MAX_QUANTITY: u32 = 1_000_000;
pub(crate) const SCALE_QTY: i64 = 1_000;
const SCALE_RATE: i64 = 10_000;

pub(crate) fn today(now_ms: i64, utc_offset_minutes: i32) -> Result<Date, PurchasingError> {
    let error = || PurchasingError::invalid("date", "error.purchasing.invalidDate");
    if !(-1440..=1440).contains(&utc_offset_minutes) {
        return Err(error());
    }
    let local_ms = i128::from(now_ms) + i128::from(utc_offset_minutes) * 60_000;
    let local =
        OffsetDateTime::from_unix_timestamp_nanos(local_ms * 1_000_000).map_err(|_| error())?;
    Ok(local.date())
}

pub(crate) fn date(value: &str, field: &'static str) -> Result<Date, PurchasingError> {
    let error = || PurchasingError::invalid(field, "error.purchasing.invalidDate");
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return Err(error());
    }
    let year = value[..4].parse().map_err(|_| error())?;
    let month = value[5..7].parse::<u8>().map_err(|_| error())?;
    let day = value[8..].parse().map_err(|_| error())?;
    if year == 0 {
        return Err(error());
    }
    Date::from_calendar_date(year, Month::try_from(month).map_err(|_| error())?, day)
        .map_err(|_| error())
}

pub(crate) fn due_date(date: Date, terms_days: u32) -> Result<Date, PurchasingError> {
    date.checked_add(Duration::days(i64::from(terms_days)))
        .ok_or_else(|| PurchasingError::invalid("dueDate", "error.purchasing.invalidDate"))
}

pub(crate) fn text(
    value: &str,
    field: &'static str,
    max: usize,
    required: bool,
) -> Result<String, PurchasingError> {
    let value = value.trim();
    if required && value.is_empty() {
        return Err(PurchasingError::Invalid {
            field,
            message: Message::new("error.required").with("field", label(field)),
        });
    }
    if value.chars().count() > max {
        return Err(PurchasingError::Invalid {
            field,
            message: Message::new("error.tooLong")
                .with("field", label(field))
                .with("max", max),
        });
    }
    Ok(value.to_owned())
}

fn label(field: &str) -> Message {
    Message::new(match field {
        "description" => "error.label.description",
        "notes" => "error.label.notes",
        "invoiceNumber" => "error.label.purchasing.invoiceNumber",
        _ => "error.label.reference",
    })
}

pub(crate) fn quantity(value: f64, uom: &str) -> Result<i64, PurchasingError> {
    let decimals = matches!(uom, "m" | "l" | "kg");
    let units = scaled_integer(value, if decimals { 1000.0 } else { 1.0 });
    units
        .filter(|_| (0.0..=f64::from(MAX_QUANTITY)).contains(&value))
        .map(|n| if decimals { n } else { n * SCALE_QTY })
        .ok_or_else(|| PurchasingError::Invalid {
            field: "quantity",
            message: Message::new(if decimals {
                "error.purchasing.decimalQuantity"
            } else {
                "error.purchasing.wholeQuantity"
            })
            .with("max", MAX_QUANTITY),
        })
}

pub(crate) fn money(value: f64, field: &'static str) -> Result<i64, PurchasingError> {
    scaled_integer(value, 100.0)
        .filter(|n| (0..=MAX_SEN).contains(n) && value >= 0.0)
        .ok_or_else(|| PurchasingError::invalid(field, "error.purchasing.invalidMoney"))
}

fn scaled_integer(value: f64, scale: f64) -> Option<i64> {
    let scaled = value * scale;
    let whole = scaled.round();
    let noise = (scaled.abs().max(1.0) * f64::EPSILON * 2.0).min(0.25);
    (scaled.is_finite() && (scaled - whole).abs() <= noise).then_some(whole as i64)
}

pub(crate) fn units(milli: i64) -> f64 {
    milli as f64 / SCALE_QTY as f64
}

pub(crate) fn rupiah(sen: i64) -> f64 {
    sen as f64 / 100.0
}

pub(crate) fn rate(rate: u32, field: &'static str) -> Result<(), PurchasingError> {
    if rate > SCALE_RATE as u32 {
        return Err(PurchasingError::invalid(
            field,
            "error.purchasing.invalidRate",
        ));
    }
    Ok(())
}

pub(crate) fn line_amount(qty: i64, price: i64, discount_bp: u32) -> Result<i64, PurchasingError> {
    checked_amount(round_ratio(
        i128::from(qty) * i128::from(price) * i128::from(SCALE_RATE - i64::from(discount_bp)),
        SCALE_QTY * SCALE_RATE,
    ))
}

pub(crate) fn net_unit_cost(amount: i64, qty: i64) -> i64 {
    round_ratio(i128::from(amount) * i128::from(SCALE_QTY), qty) as i64
}

pub(crate) fn receipt_value(qty: i64, unit_cost: i64) -> i64 {
    round_ratio(i128::from(qty) * i128::from(unit_cost), SCALE_QTY) as i64
}

/// All document amounts are non-negative; half-up is half away from zero here.
fn round_ratio(numerator: i128, denominator: i64) -> i128 {
    (numerator + i128::from(denominator / 2)) / i128::from(denominator)
}

fn checked_amount(amount: i128) -> Result<i64, PurchasingError> {
    i64::try_from(amount)
        .ok()
        .filter(|&n| n <= MAX_SEN)
        .ok_or_else(|| PurchasingError::invalid("total", "error.purchasing.amountOverflow"))
}

pub(crate) struct Amounts {
    subtotal: i64,
    tax_rate_bp: Option<u32>,
    tax: i64,
    pub(crate) total: i64,
}

impl Amounts {
    pub(crate) fn sum(
        lines: impl IntoIterator<Item = Result<i64, PurchasingError>>,
        tax_rate_bp: Option<u32>,
    ) -> Result<Self, PurchasingError> {
        let subtotal = lines.into_iter().try_fold(0i64, |sum, line| {
            checked_amount(i128::from(sum) + i128::from(line?))
        })?;
        let tax = round_ratio(
            i128::from(subtotal) * i128::from(tax_rate_bp.unwrap_or(0)),
            SCALE_RATE,
        ) as i64;
        let total = checked_amount(i128::from(subtotal) + i128::from(tax))?;
        Ok(Self {
            subtotal,
            tax_rate_bp,
            tax,
            total,
        })
    }

    pub(crate) fn dto(&self) -> PurchaseAmountsDto {
        PurchaseAmountsDto {
            subtotal: rupiah(self.subtotal),
            tax_rate_bp: self.tax_rate_bp,
            tax: rupiah(self.tax),
            total: rupiah(self.total),
        }
    }
}

pub(crate) fn payment_status(
    total: i64,
    paid: i64,
    due_date: &str,
    today: &str,
) -> BillPaymentStatus {
    if total == paid {
        BillPaymentStatus::Paid
    } else if today > due_date {
        BillPaymentStatus::Overdue
    } else if paid > 0 {
        BillPaymentStatus::PartlyPaid
    } else {
        BillPaymentStatus::Unpaid
    }
}
