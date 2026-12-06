use kemxtri_organizer_core::price::MAX_SAFE_RUPIAH;
use serde_json::Value;
use thiserror::Error;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSelection {
    /// Server-owned revision that changes with the address, origin, parcel, or price inputs.
    pub request_revision: String,
    pub courier_code: String,
    pub service_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdrShippingRate {
    pub total_rp: i64,
    pub base_rp: Option<i64>,
    pub discount_rp: Option<i64>,
    pub surcharge_rp: Option<i64>,
    pub insurance_rp: Option<i64>,
    pub cod_rp: Option<i64>,
    pub duration: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShippingQuote {
    selection: RateSelection,
    observed_at_ms: i64,
    expires_at_ms: i64,
    rate: IdrShippingRate,
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum ShippingQuoteError {
    #[error("invalid quote validity period")]
    InvalidPeriod,
    #[error("invalid Biteship rate response")]
    InvalidResponse,
    #[error("the selected courier service is unavailable")]
    ServiceUnavailable,
}

impl ShippingQuote {
    /// Biteship Rates v1 returns prices by service. Core sets the validity period.
    /// Call this on a successful HTTP response to the server's rate request.
    pub fn from_biteship_response(
        selection: RateSelection,
        observed_at_ms: i64,
        expires_at_ms: i64,
        response: &Value,
    ) -> Result<Self, ShippingQuoteError> {
        use ShippingQuoteError::{InvalidPeriod, InvalidResponse, ServiceUnavailable};

        if expires_at_ms <= observed_at_ms {
            return Err(InvalidPeriod);
        }
        if response["success"].as_bool() != Some(true)
            || response["object"].as_str() != Some("courier_pricing")
        {
            return Err(InvalidResponse);
        }
        let pricing = response["pricing"].as_array().ok_or(InvalidResponse)?;
        let mut matches = pricing.iter().filter(|rate| {
            rate["courier_code"].as_str() == Some(selection.courier_code.as_str())
                && rate["courier_service_code"].as_str() == Some(selection.service_code.as_str())
        });
        let selected = matches.next().ok_or(ServiceUnavailable)?;
        if matches.next().is_some() || selected["currency"].as_str() != Some("IDR") {
            return Err(InvalidResponse);
        }

        let amount = |field: &str| match selected.get(field) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => value
                .as_i64()
                .filter(|amount| (0..=MAX_SAFE_RUPIAH).contains(amount))
                .map(Some)
                .ok_or(InvalidResponse),
        };
        let rate = IdrShippingRate {
            total_rp: amount("price")?.ok_or(InvalidResponse)?,
            base_rp: amount("shipping_fee")?,
            discount_rp: amount("shipping_fee_discount")?,
            surcharge_rp: amount("shipping_fee_surcharge")?,
            insurance_rp: amount("insurance_fee")?,
            cod_rp: amount("cash_on_delivery_fee")?,
            duration: selected["duration"].as_str().map(str::to_owned),
        };
        Ok(Self {
            selection,
            observed_at_ms,
            expires_at_ms,
            rate,
        })
    }

    pub fn current_rate(&self, selection: &RateSelection, now_ms: i64) -> Option<&IdrShippingRate> {
        (self.selection == *selection
            && (self.observed_at_ms..self.expires_at_ms).contains(&now_ms))
        .then_some(&self.rate)
    }

    pub fn expires_at_ms(&self) -> i64 {
        self.expires_at_ms
    }
}
