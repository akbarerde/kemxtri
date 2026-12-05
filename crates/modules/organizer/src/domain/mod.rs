pub mod retention;

use kemxtri_organizer_core::price::{MaterialPrice, PriceTable, Tier};

use crate::OrganizerError;

pub mod verification;

/// An organizer's business profile, as the dashboard shows and saves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub contact_person: String,
    pub phone: String,
    pub address: String,
    pub city: String,
    pub postal_code: String,
    pub tax_id: String,
    /// `id` or `en`.
    pub language: String,
    /// How many times the profile was saved; send it back as the version an
    /// editor loaded.
    pub version: i64,
}

/// What an organizer sends when saving the profile.
#[derive(Clone, Debug)]
pub struct ProfileInput {
    pub name: String,
    pub contact_person: String,
    pub phone: String,
    pub address: String,
    pub city: String,
    pub postal_code: String,
    pub tax_id: String,
    pub language: String,
}

impl ProfileInput {
    /// Trims every text field and checks lengths, the required name and
    /// phone, the language and the five-digit postal code.
    pub(crate) fn checked(mut self) -> Result<Self, OrganizerError> {
        for (value, max) in [
            (&mut self.name, 80),
            (&mut self.contact_person, 60),
            (&mut self.phone, 30),
            (&mut self.address, 240),
            (&mut self.city, 60),
            (&mut self.postal_code, 5),
            (&mut self.tax_id, 30),
        ] {
            *value = value.trim().to_owned();
            if value.chars().count() > max {
                return Err(OrganizerError::InvalidProfile);
            }
        }
        if self.name.is_empty()
            || self.phone.is_empty()
            || !is_language(&self.language)
            || !self.postal_code.is_empty()
                && (self.postal_code.len() != 5
                    || !self.postal_code.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(OrganizerError::InvalidProfile);
        }
        Ok(self)
    }
}

pub(crate) fn is_language(value: &str) -> bool {
    matches!(value, "id" | "en")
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
