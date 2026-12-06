use kemxtri_organizer_core::price::{PriceItem, PriceTable, price_order, price_order_idr};
use serde_json::json;

use super::*;

const FIXTURE: &str = include_str!("f03-04-2026-12-05.json");

fn selection(revision: &str, service: &str) -> RateSelection {
    RateSelection {
        request_revision: revision.into(),
        courier_code: "jne".into(),
        service_code: service.into(),
    }
}

#[test]
fn only_the_current_request_and_service_can_use_the_quote() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let now = fixture["observedAtMs"].as_i64().unwrap();
    let expires = now + fixture["validForMs"].as_i64().unwrap();
    let original = selection("synthetic-address-1-parcel-1", "reg");
    let address_changed = selection("synthetic-address-2-parcel-1", "reg");
    let parcel_changed = selection("synthetic-address-1-parcel-2", "reg");
    let service_changed = selection("synthetic-address-1-parcel-1", "yes");
    let quote = ShippingQuote::from_biteship_response(
        original.clone(),
        now,
        expires,
        &fixture["initialRates"],
    )
    .unwrap();

    assert_eq!(quote.expires_at_ms(), expires);
    assert!(quote.current_rate(&original, now - 1).is_none());
    let rate = quote.current_rate(&original, expires - 1).unwrap();
    assert_eq!(rate.total_rp, 50_000);
    assert_eq!(rate.base_rp, Some(48_000));
    assert_eq!(rate.surcharge_rp, Some(2_000));
    assert!(quote.current_rate(&original, expires).is_none());
    for changed in [&address_changed, &parcel_changed, &service_changed] {
        assert!(quote.current_rate(changed, now).is_none());
    }

    for (selection, rates, observed, expected) in [
        (original, "refreshedRates", expires, 60_000),
        (address_changed, "otherAddressRates", now, 40_000),
        (service_changed, "initialRates", now, 70_000),
    ] {
        let renewed = ShippingQuote::from_biteship_response(
            selection.clone(),
            observed,
            observed + 60_000,
            &fixture[rates],
        )
        .unwrap();
        assert_eq!(
            renewed.current_rate(&selection, observed).unwrap().total_rp,
            expected
        );
    }
}

#[test]
fn unverified_rates_cannot_supply_the_shipping_amount() {
    use ShippingQuoteError::{InvalidPeriod, InvalidResponse, ServiceUnavailable};

    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let initial = &fixture["initialRates"];
    let selection = selection("synthetic-address-1-parcel-1", "reg");
    let parse = |response: &Value| {
        ShippingQuote::from_biteship_response(selection.clone(), 10, 20, response)
    };
    assert_eq!(parse(&fixture["providerError"]), Err(InvalidResponse));
    assert_eq!(
        parse(&json!({"success": true, "object": "courier_pricing", "pricing": []})),
        Err(ServiceUnavailable)
    );
    assert_eq!(
        ShippingQuote::from_biteship_response(selection.clone(), 10, 10, initial),
        Err(InvalidPeriod)
    );

    for (field, invalid) in [
        ("price", json!(-1)),
        ("price", json!(42.25)),
        ("price", json!(9_007_199_254_740_992_i64)),
        ("price", Value::Null),
        ("currency", json!("USD")),
        ("currency", Value::Null),
    ] {
        let mut response = initial.clone();
        response["pricing"][0][field] = invalid;
        assert_eq!(parse(&response), Err(InvalidResponse));
    }
    let mut duplicate = initial.clone();
    duplicate["pricing"]
        .as_array_mut()
        .unwrap()
        .push(initial["pricing"][0].clone());
    assert_eq!(parse(&duplicate), Err(InvalidResponse));

    let mut at_limit = initial.clone();
    at_limit["pricing"][0]["price"] = json!(9_007_199_254_740_991_i64);
    let quote = parse(&at_limit).unwrap();
    assert_eq!(
        quote.current_rate(&selection, 10).unwrap().total_rp,
        MAX_SAFE_RUPIAH
    );
}

#[test]
fn integer_amounts_match_the_legacy_estimate_and_repricing_keeps_original_amounts() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let table: PriceTable = serde_json::from_value(fixture["publishedTable"].clone()).unwrap();
    let items: Vec<PriceItem> = serde_json::from_value(fixture["items"].clone()).unwrap();
    let now = fixture["observedAtMs"].as_i64().unwrap();
    let selection = selection("synthetic-address-1-parcel-1", "reg");
    let price = |rates: &Value, observed| {
        let quote = ShippingQuote::from_biteship_response(
            selection.clone(),
            observed,
            observed + 60_000,
            rates,
        )
        .unwrap();
        let shipping = quote.current_rate(&selection, observed).unwrap().total_rp;
        price_order_idr(&table, &items, shipping).unwrap()
    };
    let original = price(&fixture["initialRates"], now);
    let legacy = price_order(&table, &items, 50_000).unwrap();
    assert_eq!(
        serde_json::to_value(legacy).unwrap(),
        fixture["legacyEstimate"]
    );
    assert_eq!(original.currency, "IDR");
    assert_eq!(original.lines[0].unit_minor, 400_000);
    assert_eq!(original.lines[0].amount_minor, 40_000_000);
    assert_eq!(original.lines[1].unit_minor, 400_000);
    assert_eq!(original.lines[1].amount_minor, 20_000_000);
    assert_eq!(original.shipping_minor, 5_000_000);
    assert_eq!(original.subtotal_minor, 65_000_000);
    assert_eq!(original.tax_minor, 7_150_000);
    assert_eq!(
        Some(original.total_minor),
        fixture["expectedInvoiceTotalsMinor"]["initial"].as_i64()
    );
    let refreshed = price(&fixture["refreshedRates"], now + 60_000);
    assert_eq!(
        Some(refreshed.total_minor),
        fixture["expectedInvoiceTotalsMinor"]["refreshed"].as_i64()
    );
    assert_eq!(refreshed.lines, original.lines);
    assert_eq!(original.total_minor, 72_150_000);
}
