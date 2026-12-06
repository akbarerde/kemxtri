//! Physical inspection of a shipment allocation supplied by Fulfillment.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptScope {
    pub organizer_id: String,
    pub activity_id: String,
    pub order_id: String,
}

pub struct ShipmentManifest {
    pub scope: ReceiptScope,
    pub shipment_id: String,
    pub allocation_version: u32,
    pub waybill: String,
    pub items: BTreeMap<String, ManifestItem>,
}

pub struct ManifestItem {
    pub planned_quantity: u32,
    pub qr_uids: Option<BTreeSet<String>>,
}

/// The service resolves these values from authenticated access, the order and private storage.
pub struct ReceiptAccess<'a> {
    pub scope: &'a ReceiptScope,
    pub actor_id: &'a str,
    pub designated_receiver_id: &'a str,
    pub can_inspect: bool,
    pub verified_photo_refs: &'a BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damage {
    pub quantity: u32,
    pub photo_refs: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QrEvidence {
    Scans {
        unique_uids: BTreeSet<String>,
        unreadable_quantity: u32,
    },
    ReportedMissing(BTreeSet<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInspection {
    pub received_quantity: u32,
    pub fit_quantity: u32,
    pub damage_by_kind: BTreeMap<String, Damage>,
    pub qr_evidence: Option<QrEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectionSubmission {
    pub operation_id: String,
    pub allocation_version: u32,
    pub expected_revision: u32,
    pub waybill: String,
    pub items: BTreeMap<String, ItemInspection>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrReconciliation {
    pub matched_quantity: u32,
    /// Allocated UIDs without an unambiguous scan on their assigned item.
    pub unmatched_uids: BTreeSet<String>,
    /// Unambiguous scans outside this item's allocation.
    pub unexpected_uids: BTreeSet<String>,
    pub unreadable_quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemReceipt {
    pub planned_quantity: u32,
    pub shortage_quantity: u32,
    pub excess_quantity: u32,
    pub damaged_quantity: u32,
    pub qr_reconciliation: Option<QrReconciliation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectionRecord {
    pub scope: ReceiptScope,
    pub shipment_id: String,
    pub receiver_id: String,
    pub recorded_at_ms: i64,
    pub revision: u32,
    /// UIDs scanned under multiple items that need to be reconciled against the physical count.
    pub cross_item_uid_conflicts: BTreeSet<String>,
    pub submission: InspectionSubmission,
    pub results: BTreeMap<String, ItemReceipt>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum InspectionDecision<'a> {
    Record(Box<InspectionRecord>),
    Replay(&'a InspectionRecord),
}

#[derive(Debug, PartialEq, Eq, Error)]
pub enum InspectionError {
    #[error("receiver has no access to this inspection")]
    Forbidden,
    #[error("operation id is invalid")]
    InvalidOperationId,
    #[error("operation id already used for a different inspection")]
    OperationConflict,
    #[error("the shipment allocation or inspection revision has changed")]
    StaleInspection,
    #[error("the shipment manifest is invalid")]
    InvalidManifest,
    #[error("the waybill and inspected items must match the shipment")]
    ShipmentMismatch,
    #[error("invalid quantities or damage evidence for item {0}")]
    InvalidCounts(String),
    #[error("invalid or incomplete QR evidence for item {0}")]
    InvalidQrEvidence(String),
}

/// Decide a shipment inspection write. The caller must load trusted snapshots and append
/// `Record` in the same transaction, serializing writers by shipment within the scope.
/// A `Replay` reuses the original audit record. Neither decision confirms the entire order.
pub fn confirm_inspection<'a>(
    access: &ReceiptAccess<'_>,
    manifest: &ShipmentManifest,
    submission: InspectionSubmission,
    history: &'a [InspectionRecord],
    now_ms: i64,
) -> Result<InspectionDecision<'a>, InspectionError> {
    if !access.can_inspect
        || access.scope != &manifest.scope
        || access.actor_id.is_empty()
        || access.actor_id != access.designated_receiver_id
    {
        return Err(InspectionError::Forbidden);
    }
    if submission.operation_id.is_empty()
        || submission.operation_id.len() > 128
        || !submission
            .operation_id
            .bytes()
            .all(|b| b.is_ascii_graphic())
    {
        return Err(InspectionError::InvalidOperationId);
    }

    let mut revision = 0;
    for prior in history.iter().filter(|record| {
        record.scope == manifest.scope && record.shipment_id == manifest.shipment_id
    }) {
        if prior.submission.operation_id == submission.operation_id {
            return if prior.receiver_id == access.actor_id && prior.submission == submission {
                Ok(InspectionDecision::Replay(prior))
            } else {
                Err(InspectionError::OperationConflict)
            };
        }
        revision = revision.max(prior.revision);
    }
    if submission.allocation_version != manifest.allocation_version
        || submission.expected_revision != revision
    {
        return Err(InspectionError::StaleInspection);
    }
    let revision = revision
        .checked_add(1)
        .ok_or(InspectionError::StaleInspection)?;

    let mut allocated = HashSet::new();
    if manifest.waybill.trim().is_empty()
        || manifest.items.is_empty()
        || manifest.items.values().any(|item| {
            item.planned_quantity == 0
                || item.qr_uids.as_ref().is_some_and(|uids| {
                    uids.len() != item.planned_quantity as usize
                        || uids
                            .iter()
                            .any(|uid| uid.trim().is_empty() || !allocated.insert(uid))
                })
        })
    {
        return Err(InspectionError::InvalidManifest);
    }
    if submission.waybill != manifest.waybill || submission.items.keys().ne(manifest.items.keys()) {
        return Err(InspectionError::ShipmentMismatch);
    }

    let scan_entire_shipment = submission.items.iter().any(|(id, inspection)| {
        let item = &manifest.items[id];
        item.qr_uids.is_some()
            && inspection.received_quantity < item.planned_quantity
            && !matches!(inspection.qr_evidence, Some(QrEvidence::ReportedMissing(_)))
    });
    let mut scanned = HashSet::new();
    let mut conflicts = BTreeSet::new();
    for inspection in submission.items.values() {
        if let Some(QrEvidence::Scans { unique_uids, .. }) = &inspection.qr_evidence {
            conflicts.extend(unique_uids.iter().filter(|uid| !scanned.insert(*uid)));
        }
    }

    let mut results = BTreeMap::new();
    for (id, inspection) in &submission.items {
        let item = &manifest.items[id];
        let damaged_quantity = inspection
            .received_quantity
            .checked_sub(inspection.fit_quantity)
            .ok_or_else(|| InspectionError::InvalidCounts(id.clone()))?;
        let reported_damage =
            inspection
                .damage_by_kind
                .iter()
                .try_fold(0u32, |sum, (kind, damage)| {
                    if kind.trim().is_empty()
                        || damage.quantity == 0
                        || damage.quantity > damaged_quantity
                        || damage.photo_refs.is_empty()
                        || !damage.photo_refs.is_subset(access.verified_photo_refs)
                    {
                        return None;
                    }
                    Some(sum.saturating_add(damage.quantity))
                });
        // Damage categories can overlap, but every damaged unit needs a reported kind.
        if !reported_damage.is_some_and(|count| count >= damaged_quantity) {
            return Err(InspectionError::InvalidCounts(id.clone()));
        }
        let shortage_quantity = item
            .planned_quantity
            .saturating_sub(inspection.received_quantity);
        let excess_quantity = inspection
            .received_quantity
            .saturating_sub(item.planned_quantity);
        let qr_reconciliation = reconcile_qr(
            item,
            inspection,
            shortage_quantity,
            excess_quantity,
            scan_entire_shipment,
            &conflicts,
        )
        .map_err(|()| InspectionError::InvalidQrEvidence(id.clone()))?;
        results.insert(
            id.clone(),
            ItemReceipt {
                planned_quantity: item.planned_quantity,
                shortage_quantity,
                excess_quantity,
                damaged_quantity,
                qr_reconciliation,
            },
        );
    }
    Ok(InspectionDecision::Record(Box::new(InspectionRecord {
        scope: manifest.scope.clone(),
        shipment_id: manifest.shipment_id.clone(),
        receiver_id: access.actor_id.to_owned(),
        recorded_at_ms: now_ms,
        revision,
        cross_item_uid_conflicts: conflicts.into_iter().cloned().collect(),
        submission,
        results,
    })))
}

fn reconcile_qr(
    item: &ManifestItem,
    inspection: &ItemInspection,
    shortage: u32,
    excess: u32,
    scan_entire_shipment: bool,
    conflicts: &BTreeSet<&String>,
) -> Result<Option<QrReconciliation>, ()> {
    match (&item.qr_uids, &inspection.qr_evidence) {
        (None, None) => Ok(None),
        (Some(_), None) if !scan_entire_shipment && shortage == 0 && excess == 0 => Ok(None),
        (Some(planned), Some(QrEvidence::ReportedMissing(uids)))
            if !scan_entire_shipment
                && shortage > 0
                && uids.len() == shortage as usize
                && uids.is_subset(planned) =>
        {
            Ok(None)
        }
        (
            Some(planned),
            Some(QrEvidence::Scans {
                unique_uids,
                unreadable_quantity,
            }),
        ) => {
            let readable_quantity = u32::try_from(unique_uids.len()).map_err(|_| ())?;
            if readable_quantity.checked_add(*unreadable_quantity)
                != Some(inspection.received_quantity)
                || unique_uids.iter().any(|uid| uid.trim().is_empty())
            {
                return Err(());
            }
            let unmatched_uids: BTreeSet<_> = planned
                .iter()
                .filter(|uid| !unique_uids.contains(*uid) || conflicts.contains(*uid))
                .cloned()
                .collect();
            Ok(Some(QrReconciliation {
                matched_quantity: item.planned_quantity - unmatched_uids.len() as u32,
                unmatched_uids,
                unexpected_uids: unique_uids
                    .difference(planned)
                    .filter(|uid| !conflicts.contains(*uid))
                    .cloned()
                    .collect(),
                unreadable_quantity: *unreadable_quantity,
            }))
        }
        _ => Err(()),
    }
}
