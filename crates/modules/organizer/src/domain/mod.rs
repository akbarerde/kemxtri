use kemxtri_organizer_core::price::{MaterialPrice, PriceTable, Tier};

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
