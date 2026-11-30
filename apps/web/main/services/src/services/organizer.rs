//! The price table Console edits for the organizer dashboard.

use std::collections::HashSet;

use kemxtri_inventory::{Inventory, MATERIAL_CATEGORY};
use kemxtri_kernel::clock::Clock;
use kemxtri_organizer::{Organizer, OrganizerError};
use kemxtri_organizer_core::price::{PriceError, PriceTable};
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use serde::Serialize;

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct OrganizerPriceDraftDto {
    pub table: PriceTable,
    pub available_materials: Vec<String>,
    pub published_version: Option<u32>,
    /// Always false: publishing stores the table on the server. Until hub
    /// stage 5 the organizer site still serves the copy Console pushes to
    /// `/api/console/prices`; stage 5 makes it read this table instead.
    pub waiting_to_send: bool,
    /// How many times the draft was saved; send it back as `expectedRevision`.
    pub revision: f64,
}

pub fn price_draft(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
) -> Result<OrganizerPriceDraftDto, CommandError> {
    let names = material_names(tx, clock, audit)?;
    let organizer = Organizer::new(tx, clock, audit);
    Ok(OrganizerPriceDraftDto {
        table: organizer.price_draft(&names)?,
        available_materials: names,
        published_version: organizer.published_version()?,
        waiting_to_send: false,
        revision: organizer.draft_revision()?,
    })
}

pub fn save_draft(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    table: PriceTable,
    expected_revision: Option<f64>,
) -> Result<(), CommandError> {
    save_table(tx, clock, audit, table, expected_revision, |_| Ok(()))
}

pub fn publish(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    table: PriceTable,
    expected_revision: Option<f64>,
) -> Result<u32, CommandError> {
    save_table(tx, clock, audit, table, expected_revision, |organizer| {
        organizer.publish_prices()
    })
}

fn save_table<T>(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
    table: PriceTable,
    expected_revision: Option<f64>,
    finish: impl FnOnce(&Organizer<'_, '_>) -> Result<T, OrganizerError>,
) -> Result<T, CommandError> {
    let names = material_names(tx, clock, audit)?;
    let organizer = Organizer::new(tx, clock, audit);
    let current = organizer.price_draft(&names)?;
    // Preserve offered names removed or renamed in Inventory until the operator edits them.
    let allowed: HashSet<_> = names
        .iter()
        .chain(current.materials.iter().map(|m| &m.name))
        .map(|name| name.to_lowercase())
        .collect();
    for (index, material) in table.materials.iter().enumerate() {
        if !allowed.contains(&material.name.to_lowercase()) {
            return Err(
                OrganizerError::from(PriceError::UnknownMaterial { item: index as u32 }).into(),
            );
        }
    }
    organizer.save_price_draft(table, expected_revision)?;
    Ok(finish(&organizer)?)
}

fn material_names(
    tx: &Tx<'_>,
    clock: &dyn Clock,
    audit: &Audit,
) -> Result<Vec<String>, CommandError> {
    let inventory = Inventory::new(tx, clock, audit);
    let mut categories = HashSet::from([MATERIAL_CATEGORY.to_lowercase()]);
    for category in inventory.list_categories()? {
        if category
            .parent
            .as_deref()
            .is_some_and(|parent| parent.eq_ignore_ascii_case(MATERIAL_CATEGORY))
        {
            categories.insert(category.name.to_lowercase());
        }
    }
    Ok(inventory
        .list_items()?
        .into_iter()
        .filter(|item| categories.contains(&item.category.to_lowercase()))
        .map(|item| item.name)
        .collect())
}
