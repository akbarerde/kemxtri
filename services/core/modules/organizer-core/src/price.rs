use std::collections::HashSet;

use kemxtri_kernel::message::Message;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const MAX_QUANTITY: u32 = 100_000;
/// Maximum whole-rupiah amount that the legacy quote contract can represent safely.
pub const MAX_SAFE_RUPIAH: i64 = (1_i64 << 53) - 1;
const IDR_MINOR_PER_RUPIAH: i64 = 100;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct PriceTable {
    pub version: u32,
    pub materials: Vec<MaterialPrice>,
    pub qr_rp: u32,
    pub number_rp: u32,
    pub tax_rate_bp: Option<u32>,
    pub lead_days: u32,
    pub quote_above: u32,
    pub published_at_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct MaterialPrice {
    pub name: String,
    pub tiers: Vec<Tier>,
    pub minimum_qty: u32,
    pub grams_per_100: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct Tier {
    pub min_qty: u32,
    pub price_rp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct PriceItem {
    #[cfg_attr(feature = "openapi", schema(min_length = 1, max_length = 80))]
    pub material: String,
    #[cfg_attr(feature = "openapi", schema(minimum = 1, maximum = 100_000))]
    pub quantity: u32,
    pub qr: bool,
    pub number: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct QuoteLine {
    pub unit_rp: f64,
    pub quantity: u32,
    pub amount_rp: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Quote {
    pub lines: Vec<QuoteLine>,
    pub shipping_rp: f64,
    pub subtotal_rp: f64,
    pub tax_rp: f64,
    pub total_rp: f64,
    pub needs_quote: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdrQuoteLine {
    pub unit_minor: i64,
    pub quantity: u32,
    pub amount_minor: i64,
}

/// IDR amounts use the ISO 4217 scale of 100 minor units per rupiah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdrQuote {
    pub currency: &'static str,
    pub lines: Vec<IdrQuoteLine>,
    pub shipping_minor: i64,
    pub subtotal_minor: i64,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub needs_quote: bool,
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum PriceError {
    #[error("unknown material for item {item}")]
    UnknownMaterial { item: u32 },
    #[error("item {item} requires at least {minimum} pieces")]
    BelowMinimum { item: u32, minimum: u32 },
    #[error("invalid quantity for item {item}")]
    Quantity { item: u32 },
    #[error("invalid price table field: {field}")]
    Table { field: &'static str },
    #[error("amount is outside the supported range")]
    TooLarge,
}

impl PriceError {
    pub fn message(&self) -> Message {
        match *self {
            Self::UnknownMaterial { item } => {
                Message::new("error.organizer.unknownMaterial").with("item", item)
            }
            Self::BelowMinimum { item, minimum } => Message::new("error.organizer.belowMinimum")
                .with("item", item)
                .with("minimum", minimum),
            Self::Quantity { item } => Message::new("error.organizer.quantity").with("item", item),
            Self::Table { field } => {
                Message::new("error.organizer.priceTable").with("field", field)
            }
            Self::TooLarge => Message::new("error.organizer.tooLarge"),
        }
    }
}

pub fn check_table(table: &PriceTable) -> Result<(), PriceError> {
    if !(1..=20).contains(&table.materials.len()) {
        return Err(PriceError::Table { field: "materials" });
    }
    let mut names = HashSet::new();
    for material in &table.materials {
        if material.name.trim().is_empty()
            || material.name.chars().count() > 40
            || !names.insert(material.name.to_lowercase())
        {
            return Err(PriceError::Table { field: "name" });
        }
        if !(1..=10).contains(&material.tiers.len())
            || material.tiers[0].min_qty != 1
            || material
                .tiers
                .windows(2)
                .any(|pair| pair[0].min_qty >= pair[1].min_qty)
        {
            return Err(PriceError::Table { field: "tiers" });
        }
        if !(1..=MAX_QUANTITY).contains(&material.minimum_qty) {
            return Err(PriceError::Table {
                field: "minimumQty",
            });
        }
        if !(1..=100_000).contains(&material.grams_per_100) {
            return Err(PriceError::Table {
                field: "gramsPer100",
            });
        }
    }
    if table.tax_rate_bp.is_some_and(|rate| rate > 10_000) {
        return Err(PriceError::Table { field: "taxRateBp" });
    }
    if table.lead_days > 60 {
        return Err(PriceError::Table { field: "leadDays" });
    }
    if !(1..=MAX_QUANTITY).contains(&table.quote_above) {
        return Err(PriceError::Table {
            field: "quoteAbove",
        });
    }
    Ok(())
}

pub fn price_order(
    table: &PriceTable,
    items: &[PriceItem],
    shipping_rp: i64,
) -> Result<Quote, PriceError> {
    let quote = price_order_idr(table, items, shipping_rp)?;
    Ok(Quote {
        lines: quote
            .lines
            .into_iter()
            .map(|line| QuoteLine {
                unit_rp: (line.unit_minor / IDR_MINOR_PER_RUPIAH) as f64,
                quantity: line.quantity,
                amount_rp: (line.amount_minor / IDR_MINOR_PER_RUPIAH) as f64,
            })
            .collect(),
        shipping_rp: (quote.shipping_minor / IDR_MINOR_PER_RUPIAH) as f64,
        subtotal_rp: (quote.subtotal_minor / IDR_MINOR_PER_RUPIAH) as f64,
        tax_rp: (quote.tax_minor / IDR_MINOR_PER_RUPIAH) as f64,
        total_rp: (quote.total_minor / IDR_MINOR_PER_RUPIAH) as f64,
        needs_quote: quote.needs_quote,
    })
}

pub fn price_order_idr(
    table: &PriceTable,
    items: &[PriceItem],
    shipping_rp: i64,
) -> Result<IdrQuote, PriceError> {
    check_table(table)?;
    if !(0..=MAX_SAFE_RUPIAH).contains(&shipping_rp) {
        return Err(PriceError::TooLarge);
    }

    let mut lines = Vec::with_capacity(items.len());
    let mut subtotal = shipping_rp;
    let mut needs_quote = false;
    for (index, entry) in items.iter().enumerate() {
        let item = u32::try_from(index).map_err(|_| PriceError::TooLarge)?;
        let quantity = entry.quantity;
        if !(1..=MAX_QUANTITY).contains(&quantity) {
            return Err(PriceError::Quantity { item });
        }
        let name = entry.material.to_lowercase();
        let material = table
            .materials
            .iter()
            .find(|material| material.name.to_lowercase() == name)
            .ok_or(PriceError::UnknownMaterial { item })?;
        if quantity < material.minimum_qty {
            return Err(PriceError::BelowMinimum {
                item,
                minimum: material.minimum_qty,
            });
        }
        let tier = material
            .tiers
            .iter()
            .rfind(|tier| tier.min_qty <= quantity)
            .ok_or(PriceError::Table { field: "tiers" })?;
        let unit = i64::from(tier.price_rp)
            + i64::from(if entry.qr { table.qr_rp } else { 0 })
            + i64::from(if entry.number { table.number_rp } else { 0 });
        let amount = unit * i64::from(quantity);
        subtotal = subtotal.checked_add(amount).ok_or(PriceError::TooLarge)?;
        if subtotal > MAX_SAFE_RUPIAH {
            return Err(PriceError::TooLarge);
        }
        lines.push(IdrQuoteLine {
            unit_minor: unit * IDR_MINOR_PER_RUPIAH,
            quantity,
            amount_minor: amount * IDR_MINOR_PER_RUPIAH,
        });
        needs_quote |= quantity > table.quote_above;
    }

    let rate = i64::from(table.tax_rate_bp.unwrap_or(0));
    // Split before multiplying to keep the calculation exact in i64.
    let tax = subtotal / 10_000 * rate + subtotal % 10_000 * rate / 10_000;
    let total = subtotal + tax;
    if total > MAX_SAFE_RUPIAH {
        return Err(PriceError::TooLarge);
    }
    Ok(IdrQuote {
        currency: "IDR",
        lines,
        shipping_minor: shipping_rp * IDR_MINOR_PER_RUPIAH,
        subtotal_minor: subtotal * IDR_MINOR_PER_RUPIAH,
        tax_minor: tax * IDR_MINOR_PER_RUPIAH,
        total_minor: total * IDR_MINOR_PER_RUPIAH,
        needs_quote,
    })
}
