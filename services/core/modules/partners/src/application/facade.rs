//! The customer and supplier use cases.

use kemxtri_kernel::{clock::Clock, message::Message};
use kemxtri_postgres::{Audit, Tx, expected_version, is_unique_violation};

use super::{
    dto::{PartnerDto, PartnerInput, PartnerKind},
    error::PartnersError,
};
use crate::domain::{
    CODE_MAX, DomainError, PartnerId, bounded_text, email, optional_text, payment_terms,
};
use crate::infrastructure::postgres::{PgPartners, Saved};

pub struct Partners<'a, 'b> {
    repo: PgPartners<'a, 'b>,
    clock: &'a dyn Clock,
    audit: &'a Audit,
}

impl<'a, 'b> Partners<'a, 'b> {
    pub fn new(tx: &'a Tx<'b>, clock: &'a dyn Clock, audit: &'a Audit) -> Self {
        Self {
            repo: PgPartners::new(tx),
            clock,
            audit,
        }
    }

    /// Every partner of this kind, by name ignoring case, then code.
    pub fn list(&self, kind: PartnerKind) -> Result<Vec<PartnerDto>, PartnersError> {
        Ok(self.repo.list(kind)?)
    }

    pub fn has_partners(&self) -> Result<bool, PartnersError> {
        Ok(self.repo.has_partners()?)
    }

    pub fn get(&self, id: &str) -> Result<PartnerDto, PartnersError> {
        self.repo
            .find(partner_id(id)?)?
            .ok_or_else(|| not_found(id))
    }

    /// `get` for a document that is about to refer to the partner: the row
    /// stays share-locked until commit, so a delete can't slip in between.
    pub fn get_for_use(&self, id: &str) -> Result<PartnerDto, PartnersError> {
        self.repo
            .find_shared(partner_id(id)?)?
            .ok_or_else(|| not_found(id))
    }

    /// Locks the partners about to be deleted, before their references are counted.
    pub fn lock(&self, ids: &[String]) -> Result<(), PartnersError> {
        Ok(self.repo.lock(ids)?)
    }

    pub fn next_code(&self, kind: PartnerKind) -> Result<String, PartnersError> {
        let prefix = match kind {
            PartnerKind::Customer => "CUS-",
            PartnerKind::Supplier => "SUP-",
        };
        let key_prefix = prefix.to_ascii_lowercase();
        let highest = self
            .repo
            .code_keys(kind)?
            .iter()
            .filter_map(|code| {
                let digits = code.strip_prefix(&key_prefix)?;
                if digits.bytes().all(|byte| byte.is_ascii_digit()) {
                    digits.parse::<u64>().ok()
                } else {
                    None
                }
            })
            .max()
            .unwrap_or(0);
        let code = format!("{prefix}{:04}", highest.saturating_add(1));
        if code.len() > CODE_MAX {
            return Err(PartnersError::Invalid {
                field: "code",
                message: Message::new("error.partners.codeSequenceExhausted").with("max", CODE_MAX),
            });
        }
        Ok(code)
    }

    pub fn add(&self, kind: PartnerKind, input: PartnerInput) -> Result<PartnerDto, PartnersError> {
        let input = validate(&input)?;
        self.repo
            .insert(
                PartnerId::new(),
                kind,
                &input,
                self.clock.now_unix_ms(),
                self.audit,
            )
            .map_err(|error| save_error(error, &input.code))
    }

    pub fn update(&self, id: &str, input: PartnerInput) -> Result<PartnerDto, PartnersError> {
        let input = validate(&input)?;
        let saved = self
            .repo
            .update(
                partner_id(id)?,
                &input,
                expected_version(input.expected_version),
                self.clock.now_unix_ms(),
                self.audit,
            )
            .map_err(|error| save_error(error, &input.code))?;
        saved_partner(saved, id)
    }

    pub fn set_active(&self, id: &str, active: bool) -> Result<PartnerDto, PartnersError> {
        let saved = self.repo.set_active(
            partner_id(id)?,
            active,
            self.clock.now_unix_ms(),
            self.audit,
        )?;
        saved_partner(saved, id)
    }

    /// Deletes all given partners in one savepoint. Unknown ids are skipped.
    pub fn delete(&self, ids: &[String]) -> Result<(), PartnersError> {
        self.repo.atomically(|| {
            for id in ids.iter().filter_map(|id| id.parse::<PartnerId>().ok()) {
                self.repo.delete(id)?;
            }
            Ok(())
        })
    }
}

fn validate(input: &PartnerInput) -> Result<PartnerInput, DomainError> {
    Ok(PartnerInput {
        code: bounded_text(&input.code, "code", CODE_MAX)?,
        name: bounded_text(&input.name, "name", 80)?,
        contact_person: optional_text(&input.contact_person, "contactPerson", 60)?,
        phone: optional_text(&input.phone, "phone", 30)?,
        email: email(&input.email)?,
        address: optional_text(&input.address, "address", 240)?,
        city: optional_text(&input.city, "city", 60)?,
        tax_id: optional_text(&input.tax_id, "taxId", 30)?,
        payment_terms_days: payment_terms(input.payment_terms_days)?,
        notes: optional_text(&input.notes, "notes", 500)?,
        expected_version: input.expected_version,
    })
}

fn partner_id(id: &str) -> Result<PartnerId, PartnersError> {
    id.parse().map_err(|_| not_found(id))
}

fn not_found(id: &str) -> PartnersError {
    PartnersError::NotFound { id: id.to_owned() }
}

fn saved_partner(saved: Saved, id: &str) -> Result<PartnerDto, PartnersError> {
    match saved {
        Saved::Done(partner) => Ok(*partner),
        Saved::Missing => Err(not_found(id)),
        Saved::Stale => Err(PartnersError::VersionConflict),
    }
}

fn save_error(error: postgres::Error, code: &str) -> PartnersError {
    if is_unique_violation(&error) {
        PartnersError::DuplicateCode {
            code: code.to_owned(),
        }
    } else {
        error.into()
    }
}
