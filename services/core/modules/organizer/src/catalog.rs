//! The Core wristband catalog reads published legacy prices at their source.

use kemxtri_organizer_core::price::{MaterialPrice, PriceTable, check_table};
use kemxtri_postgres::{ModuleMigrations, Tx};
use serde::Deserialize;
use serde_json::Value;

use crate::OrganizerError;

pub fn migrations() -> ModuleMigrations {
    ModuleMigrations {
        module: "catalog",
        schema: "catalog",
        steps: &[(1, include_str!("infrastructure/catalog.sql"))],
    }
}

#[derive(Debug, PartialEq)]
pub struct PublishedPrices {
    pub table: PriceTable,
    pub saved_at_ms: i64,
    pub revision: i64,
}

#[derive(Debug, PartialEq)]
pub enum PriceMatch {
    Missing,
    Matched(MaterialPrice),
    Ambiguous(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureCombination {
    Plain,
    Number,
    Qr,
    QrNumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClosureSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Calibration {
    /// Legacy or estimated values that no printer measurement has confirmed.
    Assumed,
    Calibrated,
}

/// Layout parameters of the current template revision. A `None` value is
/// unknown, and only `Calibrated` values come with measurement evidence.
#[derive(Debug, PartialEq, Deserialize)]
pub struct TemplateParameters {
    pub calibration: Calibration,
    pub evidence_ref: Option<String>,
    pub print_area_width_mm: Option<f64>,
    pub print_area_height_mm: Option<f64>,
    pub slot_width_mm: Option<f64>,
    pub slot_height_mm: Option<f64>,
    pub slots_per_sheet: Option<u32>,
    pub bleed_mm: Option<f64>,
    pub trim_tolerance_mm: Option<f64>,
    pub font_min_pt: Option<f64>,
    pub qr_min_module_mm: Option<f64>,
    pub upload_formats: Vec<String>,
    pub upload_max_bytes: Option<u64>,
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct CatalogOffer {
    pub feature_combination: FeatureCombination,
    pub closure_side: ClosureSide,
    pub printer_profile: String,
    pub evidence_ref: String,
    pub parameters: Value,
}

#[derive(Debug, PartialEq)]
pub struct CatalogVariant {
    pub id: String,
    pub material: String,
    pub family: String,
    pub template_revision: i32,
    pub parameters: TemplateParameters,
    pub price: PriceMatch,
    /// Each offer is valid only on its approved closure side and printer profile.
    pub offers: Vec<CatalogOffer>,
}

impl CatalogVariant {
    pub fn offer_for(
        &self,
        combination: FeatureCombination,
        side: ClosureSide,
        printer_profile: &str,
    ) -> Option<&CatalogOffer> {
        self.offers.iter().find(|offer| {
            offer.feature_combination == combination
                && offer.closure_side == side
                && offer.printer_profile == printer_profile
        })
    }
}

#[derive(Debug, PartialEq)]
pub struct Catalog {
    pub published_prices: Option<PublishedPrices>,
    pub variants: Vec<CatalogVariant>,
    pub unmapped_materials: Vec<String>,
}

/// Read the latest published version (or a named historical version) and the
/// current templates in one database snapshot. Historical prices are for
/// reconciliation, and an unknown requested version never falls back.
pub fn load(tx: &Tx<'_>, version: Option<u32>) -> Result<Option<Catalog>, OrganizerError> {
    let requested = version.map(i64::from);
    let rows = tx.query(
        "WITH selected AS (
             SELECT version, json, saved_at_ms, revision
             FROM catalog.legacy_price_tables
             WHERE $1::bigint IS NULL OR version = $1
             ORDER BY version DESC LIMIT 1
         )
         SELECT p.version, p.json, p.saved_at_ms, p.revision, v.id, v.material, v.family,
                v.current_template_revision,
                COALESCE(v.is_available AND v.approved_price = p.json
                         AND v.approved_price_generation = COALESCE((
                             SELECT generation FROM audit.target_generations
                             WHERE target_type = 'organizer.price_tables'
                         ), 0)
                         AND p.version = (SELECT max(version) FROM catalog.legacy_price_tables), false),
                COALESCE((
                    SELECT jsonb_agg(to_jsonb(a) ORDER BY a.feature_combination, a.closure_side, a.printer_profile)
                    FROM catalog.print_template_approvals a
                    WHERE a.variant_id = v.id AND a.revision = v.current_template_revision
                ), '[]'::jsonb),
                (SELECT to_jsonb(r) FROM catalog.print_template_revisions r
                 WHERE r.variant_id = v.id AND r.revision = v.current_template_revision)
         FROM catalog.product_variants v
         LEFT JOIN selected p ON true
         ORDER BY v.id",
        &[&requested],
    )?;
    let first = rows
        .first()
        .ok_or_else(|| OrganizerError::Storage("catalog has no variants".into()))?;
    let published_prices = match first.try_get::<_, Option<i64>>(0)? {
        Some(version) => {
            let table: PriceTable = serde_json::from_value(first.try_get(1)?)?;
            if version <= 0 || i64::from(table.version) != version {
                return Err(OrganizerError::Storage(
                    "catalog price version differs from source row".into(),
                ));
            }
            check_table(&table)?;
            Some(PublishedPrices {
                table,
                saved_at_ms: first.try_get(2)?,
                revision: first.try_get(3)?,
            })
        }
        None if requested.is_some() => return Ok(None),
        None => None,
    };
    let materials = published_prices
        .as_ref()
        .map_or(&[][..], |p| p.table.materials.as_slice());
    let mut variants = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get(4)?;
        let matches: Vec<_> = materials
            .iter()
            .filter(|entry| legacy_variant(&entry.name) == Some(id.as_str()))
            .collect();
        let price = match matches.as_slice() {
            [] => PriceMatch::Missing,
            [entry] => PriceMatch::Matched((*entry).clone()),
            entries => {
                PriceMatch::Ambiguous(entries.iter().map(|entry| entry.name.clone()).collect())
            }
        };
        let offers = if row.try_get::<_, bool>(8)? && matches!(price, PriceMatch::Matched(_)) {
            serde_json::from_value(row.try_get(9)?)?
        } else {
            Vec::new()
        };
        variants.push(CatalogVariant {
            id,
            material: row.try_get(5)?,
            family: row.try_get(6)?,
            template_revision: row.try_get(7)?,
            parameters: serde_json::from_value(row.try_get(10)?)?,
            price,
            offers,
        });
    }
    let unmapped_materials = materials
        .iter()
        .filter(|entry| legacy_variant(&entry.name).is_none())
        .map(|entry| entry.name.clone())
        .collect();
    Ok(Some(Catalog {
        published_prices,
        variants,
        unmapped_materials,
    }))
}

fn legacy_variant(name: &str) -> Option<&'static str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "art paper" => Some("paper-art"),
        "lmo" | "lmo paper" => Some("paper-lmo"),
        "tyvek" | "tyvek paper" | "tyvek® paper" | "tyvek(r) paper" => Some("paper-tyvek"),
        "polyester" => Some("fabric-polyester"),
        "satin" => Some("fabric-satin"),
        "tissue" => Some("fabric-tissue"),
        _ => None,
    }
}
