use kemxtri_organizer_core::price::{MaterialPrice, PriceTable, Tier};
use url::Url;

pub(crate) fn server_url(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let url = Url::parse(trimmed).ok()?;
    let allowed_scheme =
        url.scheme() == "https" || (url.scheme() == "http" && url.host_str() == Some("localhost"));
    (allowed_scheme
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none())
    .then(|| url.as_str().trim_end_matches('/').to_owned())
}

pub(crate) fn valid_token(value: &str) -> bool {
    value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn starter_price_table(materials: &[String]) -> PriceTable {
    PriceTable {
        version: 0,
        materials: materials
            .iter()
            .take(20)
            .map(|name| MaterialPrice {
                name: name.clone(),
                tiers: vec![Tier {
                    min_qty: 1,
                    price_rp: 0,
                }],
                minimum_qty: 1,
                grams_per_100: 1,
            })
            .collect(),
        qr_rp: 0,
        number_rp: 0,
        tax_rate_bp: Some(1100),
        lead_days: 0,
        quote_above: 100_000,
        published_at_ms: 0.0,
    }
}
