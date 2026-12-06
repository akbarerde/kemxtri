use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use serde::Serialize;
use sha2::{Digest, Sha256};

#[derive(Debug, PartialEq, Eq)]
pub enum BatchError {
    DuplicateIdentity,
    IncompleteLegacyIdentity,
    UnmatchedPrint,
    ConflictingLegacyOwner,
    NoActiveItems,
    InvalidQuantity,
    InvalidNumberRange,
    InvalidQrAllocation,
    CodeAlreadyRegistered,
    InvalidArtwork,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LegacyPrint<'a> {
    pub code: &'a str,
    pub project_id: &'a str,
    pub wristband_id: &'a str,
}

impl LegacyPrint<'_> {
    fn validate(&self) -> Result<(), BatchError> {
        if [self.code, self.project_id, self.wristband_id]
            .iter()
            .any(|value| value.trim().is_empty())
        {
            return Err(BatchError::IncompleteLegacyIdentity);
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LegacyStatus {
    Registered,
    Retired,
}

#[derive(Debug)]
pub struct LegacyRegistration<'a> {
    pub print: LegacyPrint<'a>,
    pub status: LegacyStatus,
}

pub fn reconcile_legacy<'a>(
    registry: &'a [LegacyRegistration<'a>],
    printed: &[LegacyPrint<'_>],
) -> Result<HashMap<&'a str, &'a LegacyRegistration<'a>>, BatchError> {
    let mut by_code = HashMap::new();
    for registration in registry {
        registration.print.validate()?;
        if by_code
            .insert(registration.print.code, registration)
            .is_some()
        {
            return Err(BatchError::DuplicateIdentity);
        }
    }
    for print in printed {
        print.validate()?;
        let registration = by_code.get(print.code).ok_or(BatchError::UnmatchedPrint)?;
        if registration.print != *print {
            return Err(BatchError::ConflictingLegacyOwner);
        }
    }
    Ok(by_code)
}

// Resolve both links from Core state before forwarding a legacy Studio write.
pub fn accepts_legacy_write(order_linked: bool, core_owned_code: bool) -> bool {
    !order_linked && !core_owned_code
}

#[derive(Clone, Copy)]
pub enum OrderStatus {
    PendingPayment,
    Confirmed,
    Completed,
    Cancelled,
}

pub struct Order<'a> {
    pub status: OrderStatus,
    pub items: &'a [OrderItem<'a>],
}

pub struct OrderItem<'a> {
    pub id: &'a str,
    pub cancelled: bool,
    pub quantity: u32,
    pub batches: &'a [BatchSlice<'a>],
    pub numbering: Option<Numbering<'a>>,
    pub qr: Option<QrFormat<'a>>,
    // In item order, from the allocation selected under the same Core transaction.
    pub allocated_codes: &'a [&'a str],
}

pub struct BatchSlice<'a> {
    pub id: &'a str,
    pub quantity: u32,
}

pub struct Numbering<'a> {
    pub prefix: &'a str,
    pub digits: usize,
    pub first: u64,
}

pub struct QrFormat<'a> {
    pub prefix: &'a str,
    pub digits: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    pub id: String,
    pub order_item_id: String,
    units: Vec<Unit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    // Unique with order_item_id, independently of the numbers on the wristband.
    pub item_position: u32,
    pub sequence_number: Option<String>,
    pub qr_uid: Option<String>,
}

pub fn plan_order(
    order: &Order<'_>,
    is_registered: impl Fn(&str) -> bool,
) -> Result<Vec<Batch>, BatchError> {
    if !matches!(order.status, OrderStatus::Confirmed) {
        return Ok(Vec::new());
    }
    if order.items.iter().all(|item| item.cancelled) {
        return Err(BatchError::NoActiveItems);
    }

    let mut items = HashSet::new();
    let mut batch_ids = HashSet::new();
    let mut codes = HashSet::new();
    let mut batches = Vec::new();
    for item in order.items {
        if item.id.trim().is_empty() || !items.insert(item.id) {
            return Err(BatchError::DuplicateIdentity);
        }
        if item.cancelled {
            continue;
        }

        let planned_quantity = item.batches.iter().try_fold(0_u32, |total, batch| {
            if batch.quantity == 0 {
                return Err(BatchError::InvalidQuantity);
            }
            total
                .checked_add(batch.quantity)
                .ok_or(BatchError::InvalidQuantity)
        })?;
        if item.quantity == 0 || planned_quantity != item.quantity {
            return Err(BatchError::InvalidQuantity);
        }

        let sequence_prefix = item
            .numbering
            .as_ref()
            .map(|numbering| {
                let prefix =
                    normalized_prefix(numbering.prefix).ok_or(BatchError::InvalidNumberRange)?;
                if !(1..=6).contains(&numbering.digits)
                    || numbering
                        .first
                        .checked_add(u64::from(item.quantity - 1))
                        .is_none_or(|last| last >= 10_u64.pow(numbering.digits as u32))
                {
                    return Err(BatchError::InvalidNumberRange);
                }
                Ok(prefix)
            })
            .transpose()?;

        if let Some(qr) = &item.qr {
            let prefix = normalized_prefix(qr.prefix).ok_or(BatchError::InvalidQrAllocation)?;
            if !(1..=10).contains(&qr.digits)
                || item.allocated_codes.len() != item.quantity as usize
            {
                return Err(BatchError::InvalidQrAllocation);
            }
            for &code in item.allocated_codes {
                if !code.strip_prefix(&prefix).is_some_and(|suffix| {
                    suffix.len() == qr.digits && suffix.bytes().all(|byte| byte.is_ascii_digit())
                }) {
                    return Err(BatchError::InvalidQrAllocation);
                }
                if is_registered(code) || !codes.insert(code) {
                    return Err(BatchError::CodeAlreadyRegistered);
                }
            }
        } else if !item.allocated_codes.is_empty() {
            return Err(BatchError::InvalidQrAllocation);
        }

        let mut offset = 0;
        for batch in item.batches {
            if batch.id.trim().is_empty() || !batch_ids.insert(batch.id) {
                return Err(BatchError::DuplicateIdentity);
            }
            let end = offset + batch.quantity;
            let units = (offset..end)
                .map(|index| Unit {
                    item_position: index + 1,
                    sequence_number: item.numbering.as_ref().zip(sequence_prefix.as_ref()).map(
                        |(numbering, prefix)| {
                            let width = numbering.digits;
                            let number = numbering.first + u64::from(index);
                            format!("{prefix}{number:0width$}")
                        },
                    ),
                    qr_uid: item
                        .allocated_codes
                        .get(index as usize)
                        .map(|&code| code.to_owned()),
                })
                .collect();
            batches.push(Batch {
                id: batch.id.to_owned(),
                order_item_id: item.id.to_owned(),
                units,
            });
            offset = end;
        }
    }
    Ok(batches)
}

fn normalized_prefix(prefix: &str) -> Option<String> {
    (prefix.len() <= 4 && prefix.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .then(|| prefix.to_ascii_uppercase())
}

// One persisted Core approval, including successful technical review.
#[derive(Clone, Copy)]
pub struct ApprovedArtwork<'a> {
    pub order_item_id: &'a str,
    pub design_revision: &'a str,
    pub template_version: &'a str,
    pub artwork_sha256: &'a str,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestV1<'a> {
    pub export_version: u32,
    pub batch_id: &'a str,
    pub order_item_id: &'a str,
    pub design_revision: &'a str,
    pub template_version: &'a str,
    pub artwork_sha256: &'a str,
    pub features: Features,
    pub quantity: usize,
    pub csv_sha256: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Features {
    pub sequence_number: bool,
    pub qr: bool,
}

impl Batch {
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn export_v1<'a>(
        &'a self,
        approval: ApprovedArtwork<'a>,
    ) -> Result<(ManifestV1<'a>, String), BatchError> {
        if approval.order_item_id != self.order_item_id
            || approval.design_revision.trim().is_empty()
            || approval.template_version.trim().is_empty()
            || approval.artwork_sha256.len() != 64
            || !approval
                .artwork_sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(BatchError::InvalidArtwork);
        }
        let mut csv = String::from("row,sequence_number,qr_uid\n");
        for (index, unit) in self.units.iter().enumerate() {
            let number = unit.sequence_number.as_deref().unwrap_or_default();
            let qr = unit.qr_uid.as_deref().unwrap_or_default();
            writeln!(csv, "{},{number},{qr}", index + 1).expect("writing to String");
        }
        let manifest = ManifestV1 {
            export_version: 1,
            batch_id: &self.id,
            order_item_id: &self.order_item_id,
            design_revision: approval.design_revision,
            template_version: approval.template_version,
            artwork_sha256: approval.artwork_sha256,
            features: Features {
                sequence_number: self
                    .units
                    .first()
                    .is_some_and(|unit| unit.sequence_number.is_some()),
                qr: self.units.first().is_some_and(|unit| unit.qr_uid.is_some()),
            },
            quantity: self.units.len(),
            csv_sha256: format!("{:x}", Sha256::digest(csv.as_bytes())),
        };
        Ok((manifest, csv))
    }
}
