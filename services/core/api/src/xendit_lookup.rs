use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Deserializer};
use serde_json::{Number, value::RawValue};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use url::{Host, Url};
use uuid::Uuid;

#[derive(Clone)]
pub(crate) struct Client {
    agent: ureq::Agent,
    origin: Url,
    authorization: String,
}

#[derive(Deserialize)]
pub(crate) struct Capture {
    payment_id: String,
    payment_request_id: String,
    reference_id: String,
    currency: String,
    capture_id: String,
    capture_timestamp: String,
    #[serde(deserialize_with = "capture_amount")]
    capture_amount: Number,
}

#[derive(Deserialize)]
struct Payment {
    payment_id: String,
    payment_request_id: String,
    business_id: String,
    reference_id: String,
    currency: String,
    status: String,
    captures: Option<Vec<ObservedCapture>>,
}

#[derive(Deserialize)]
struct ObservedCapture {
    capture_id: String,
    capture_timestamp: String,
    #[serde(deserialize_with = "capture_amount")]
    capture_amount: Number,
}

pub(crate) fn capture_amount<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Number, D::Error> {
    let number = Box::<RawValue>::deserialize(deserializer)?;
    canonical_amount(number.get())
        .ok_or_else(|| serde::de::Error::custom("Unsupported capture amount"))
}

// JSONB and providers can serialize the same number with different scale or
// exponent. Normalize the exact decimal without going through a binary float.
fn canonical_amount(source: &str) -> Option<Number> {
    const LIMIT: i32 = 1024;
    if !source.as_bytes().first().is_some_and(u8::is_ascii_digit) || source.len() > LIMIT as usize {
        return None;
    }
    let (mantissa, exponent) = match source.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().ok()?),
        None => (source, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let without_leading = digits.trim_start_matches('0');
    let significant = without_leading.trim_end_matches('0');
    if significant.is_empty() {
        return None;
    }
    let removed_leading = (digits.len() - without_leading.len()) as i32;
    let point = exponent.checked_add(whole.len() as i32 - removed_leading)?;
    if !(-LIMIT..=LIMIT).contains(&point) {
        return None;
    }
    let normalized = if point <= 0 {
        format!("0.{}{significant}", "0".repeat((-point) as usize))
    } else {
        let point = point as usize;
        if point >= significant.len() {
            format!("{significant}{}", "0".repeat(point - significant.len()))
        } else {
            format!("{}.{}", &significant[..point], &significant[point..])
        }
    };
    (normalized.len() <= LIMIT as usize)
        .then(|| normalized.parse().ok())
        .flatten()
}

#[derive(Clone, Copy)]
pub(crate) enum Observation {
    Matched,
    Mismatch,
    Unavailable,
}

impl Client {
    pub(crate) fn configured() -> Option<Self> {
        let key = crate::config::optional("XENDIT_LOOKUP_API_KEY")?;
        let origin = match crate::config::optional("XENDIT_LOOKUP_ORIGIN") {
            None => Url::parse("https://api.xendit.co/").ok()?,
            Some(origin) => {
                let url = Url::parse(&origin).ok()?;
                let local = match url.host() {
                    Some(Host::Ipv4(ip)) => ip.is_loopback(),
                    Some(Host::Ipv6(ip)) => ip.is_loopback(),
                    _ => false,
                };
                if !local
                    || url.scheme() != "http"
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.path() != "/"
                    || url.query().is_some()
                    || url.fragment().is_some()
                {
                    return None;
                }
                url
            }
        };
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(8)))
            .max_redirects(0)
            .proxy(None)
            .build()
            .into();
        Some(Self {
            agent,
            origin,
            authorization: format!("Basic {}", STANDARD.encode(format!("{key}:"))),
        })
    }

    pub(crate) fn observe(&self, expected: Capture, merchant: &str) -> Observation {
        let valid_id = expected
            .payment_id
            .strip_prefix("py-")
            .is_some_and(|id| id.len() == 36 && Uuid::parse_str(id).is_ok());
        if !valid_id {
            return Observation::Mismatch;
        }
        let mut url = self.origin.clone();
        url.set_path(&format!("/v3/payments/{}", expected.payment_id));
        let Ok(mut response) = self
            .agent
            .get(url.as_str())
            .header("Authorization", &self.authorization)
            .header("api-version", "2024-11-11")
            .call()
        else {
            return Observation::Unavailable;
        };
        if response.status() != 200 {
            return Observation::Unavailable;
        }
        let Ok(payment) = response
            .body_mut()
            .with_config()
            .limit(64 * 1024)
            .read_json::<Payment>()
        else {
            return Observation::Unavailable;
        };
        if payment.business_id != merchant
            || payment.payment_id != expected.payment_id
            || payment.payment_request_id != expected.payment_request_id
            || payment.reference_id != expected.reference_id
            || payment.currency != expected.currency
        {
            return Observation::Mismatch;
        }
        if payment.status != "SUCCEEDED" {
            return Observation::Unavailable;
        }
        let Some(capture) = payment
            .captures
            .into_iter()
            .flatten()
            .find(|capture| capture.capture_id == expected.capture_id)
        else {
            return Observation::Unavailable;
        };
        let timestamp = |value: &str| OffsetDateTime::parse(value, &Rfc3339).ok();
        if capture.capture_amount != expected.capture_amount
            || !timestamp(&capture.capture_timestamp)
                .zip(timestamp(&expected.capture_timestamp))
                .is_some_and(|(actual, expected)| actual == expected)
        {
            return Observation::Mismatch;
        }
        Observation::Matched
    }
}
