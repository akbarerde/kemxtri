//! Rules for stock damaged in organizer storage after it arrived in good
//! condition, shared by Organizer, Fulfillment and Payments. Callers authorize
//! the actor and run each transition under the database locks for its records.
//! The report and the stock changes share one commit, as do the shipment
//! charge, its unit allocations and the durable payment intent.

use std::collections::{BTreeMap, BTreeSet};

use kemxtri_kernel::uuid::Uuid;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StockScope {
    pub organizer_id: Uuid,
    pub activity_id: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockStatus {
    /// Not yet released as exchangeable stock.
    Inactive,
    Ready,
    Exchanged,
    Revoked,
    StorageDamaged {
        report_id: Uuid,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockUnit {
    pub id: Uuid,
    pub scope: StockScope,
    pub order_id: Uuid,
    /// The shipment inspection that accepted this unit in good condition. It
    /// exists from that delivery on, before the order is confirmed. Storage
    /// damage keeps it: the unit still counts toward receipt completeness, and
    /// its replacement is handled as a separate event and charge that never
    /// holds the order.
    pub inspection_id: Option<Uuid>,
    pub uid: Option<String>,
    pub qc_passed: bool,
    /// Set once the unit's batch is revoked, which is final. Nothing is
    /// received, reported or released from such a batch.
    pub batch_revoked: bool,
    /// The damaged original this unit replaces. The original already counts, so
    /// the order confirmation neither counts nor activates this unit (F04-07
    /// `Unit.storage_replacement`).
    pub storage_replacement: Option<Uuid>,
    pub status: StockStatus,
}

impl StockUnit {
    pub fn can_exchange(&self) -> bool {
        self.inspection_id.is_some()
            && self.uid.is_some()
            && !self.batch_revoked
            && self.status == StockStatus::Ready
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageReportRequest {
    pub id: Uuid,
    pub scope: StockScope,
    pub actor_id: Uuid,
    pub unit_ids: BTreeSet<Uuid>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamagedUnit {
    pub order_id: Uuid,
    pub inspection_id: Uuid,
    pub uid: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageReport {
    pub request: DamageReportRequest,
    pub reported_at_ms: i64,
    pub units: BTreeMap<Uuid, DamagedUnit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplacementShipping {
    Dedicated { actual_rp: i64 },
    Combined { without_rp: i64, with_rp: i64 },
}

/// The replacement part of one stored shipment. Load it from the approved
/// allocation under the shipment lock; never build it from caller input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementShipment {
    pub id: Uuid,
    pub scope: StockScope,
    /// Replacement price in whole rupiah for each original damaged unit that
    /// this shipment replaces.
    pub unit_prices_rp: BTreeMap<Uuid, i64>,
    /// Both rates of a combined shipment describe the same shipment version.
    pub shipping: ReplacementShipping,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementCharge {
    /// The shipment as billed, including the prices and rates used.
    pub shipment: ReplacementShipment,
    pub actor_id: Uuid,
    pub recorded_at_ms: i64,
    pub report_ids_by_unit: BTreeMap<Uuid, Uuid>,
    pub shipping_rp: i64,
    pub total_rp: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StorageDamageError {
    #[error("operation was already recorded with a different payload")]
    RetryConflict,
    #[error("report needs at least one unit and a reason")]
    InvalidReport,
    #[error("unit is unavailable for a storage damage report")]
    IneligibleUnit,
    #[error("unit is unavailable for a replacement charge")]
    IneligibleReplacement,
    #[error("invalid replacement amount")]
    InvalidAmount,
    #[error("unit is unavailable for a replacement receipt")]
    IneligibleReceipt,
    #[error("actor cannot receive replacements for this Activity")]
    Forbidden,
}

/// Serialize the operation by scope and report ID before reading `existing`.
/// For a new report, take the lock of every affected order in ID order,
/// then lock the stock and credential rows against exchange and revocation before
/// reading `stock`. Persist the report uniquely in its scope with its audit.
///
/// Before the order is confirmed, the report leaves the receipt revision and the
/// order's discrepancies untouched. F04-07 ships the minimal path that records
/// it there and projects the unit as `DamagedInStorage`.
pub fn record_damage(
    request: DamageReportRequest,
    reported_at_ms: i64,
    existing: Option<&DamageReport>,
    stock: &mut BTreeMap<Uuid, StockUnit>,
) -> Result<DamageReport, StorageDamageError> {
    if let Some(existing) = existing {
        return if existing.request == request {
            Ok(existing.clone())
        } else {
            Err(StorageDamageError::RetryConflict)
        };
    }
    if request.unit_ids.is_empty() || request.reason.trim().is_empty() {
        return Err(StorageDamageError::InvalidReport);
    }

    let mut units = BTreeMap::new();
    for id in &request.unit_ids {
        let unit = stock.get(id).ok_or(StorageDamageError::IneligibleUnit)?;
        let inspection_id = unit
            .inspection_id
            .ok_or(StorageDamageError::IneligibleUnit)?;
        if unit.id != *id
            || unit.scope != request.scope
            || unit.batch_revoked
            || !matches!(unit.status, StockStatus::Inactive | StockStatus::Ready)
        {
            return Err(StorageDamageError::IneligibleUnit);
        }
        units.insert(
            *id,
            DamagedUnit {
                order_id: unit.order_id,
                inspection_id,
                uid: unit.uid.clone(),
            },
        );
    }
    for id in &request.unit_ids {
        stock.get_mut(id).expect("validated stock row").status = StockStatus::StorageDamaged {
            report_id: request.id,
        };
    }

    Ok(DamageReport {
        request,
        reported_at_ms,
        units,
    })
}

/// Record the one charge of a shipment and allocate its replacements. Lock the
/// shipment and the affected report units before loading `existing` and
/// `allocations`. Enforce one charge per shipment and one allocation per
/// original unit in storage, and key the payment intent on scope and shipment ID.
///
/// A repeat for the same replacements returns the stored charge with its
/// original amounts, even if rates have moved since. Different replacements on
/// an already charged shipment are a conflict.
pub fn record_replacement_charge(
    shipment: ReplacementShipment,
    actor_id: Uuid,
    recorded_at_ms: i64,
    existing: Option<&ReplacementCharge>,
    reports: &[DamageReport],
    // Original unit ID to the shipment that has already billed its replacement.
    allocations: &mut BTreeMap<Uuid, Uuid>,
) -> Result<ReplacementCharge, StorageDamageError> {
    if let Some(existing) = existing {
        let billed = &existing.shipment;
        return if billed.id == shipment.id
            && billed.scope == shipment.scope
            && billed
                .unit_prices_rp
                .keys()
                .eq(shipment.unit_prices_rp.keys())
        {
            Ok(existing.clone())
        } else {
            Err(StorageDamageError::RetryConflict)
        };
    }
    if shipment.unit_prices_rp.is_empty() {
        return Err(StorageDamageError::IneligibleReplacement);
    }

    let shipping_rp = match shipment.shipping {
        ReplacementShipping::Dedicated { actual_rp } if actual_rp >= 0 => actual_rp,
        ReplacementShipping::Combined {
            without_rp,
            with_rp,
        } if without_rp >= 0 && with_rp >= 0 => (with_rp - without_rp).max(0),
        _ => return Err(StorageDamageError::InvalidAmount),
    };
    let total_rp = shipment
        .unit_prices_rp
        .values()
        .try_fold(shipping_rp, |total, &price| {
            if price < 0 {
                return Err(StorageDamageError::InvalidAmount);
            }
            total
                .checked_add(price)
                .ok_or(StorageDamageError::InvalidAmount)
        })?;

    let mut report_ids_by_unit = BTreeMap::new();
    for report in reports
        .iter()
        .filter(|report| report.request.scope == shipment.scope)
    {
        for id in report.units.keys() {
            if shipment.unit_prices_rp.contains_key(id)
                && (allocations.contains_key(id)
                    || report_ids_by_unit.insert(*id, report.request.id).is_some())
            {
                return Err(StorageDamageError::IneligibleReplacement);
            }
        }
    }
    if report_ids_by_unit.len() != shipment.unit_prices_rp.len() {
        return Err(StorageDamageError::IneligibleReplacement);
    }
    allocations.extend(report_ids_by_unit.keys().map(|id| (*id, shipment.id)));

    Ok(ReplacementCharge {
        shipment,
        actor_id,
        recorded_at_ms,
        report_ids_by_unit,
        shipping_rp,
        total_rp,
    })
}

/// The replacement units one stored shipment allocation carries. Load it from
/// that allocation under the order locks; never build it from caller input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementManifest {
    pub shipment_id: Uuid,
    pub scope: StockScope,
    pub unit_ids: BTreeSet<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementReceiptRequest {
    /// The inspection of one replacement shipment.
    pub inspection_id: Uuid,
    pub shipment_id: Uuid,
    pub scope: StockScope,
    pub actor_id: Uuid,
    /// Replacement units accepted in good condition. Defective or missing ones
    /// are left out.
    pub fit_unit_ids: BTreeSet<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementReceipt {
    pub request: ReplacementReceiptRequest,
    pub received_at_ms: i64,
}

/// Record the storage replacements one inspection accepted. `actor_may_receive`
/// is the actor's current permission to receive stock on the Activity, resolved
/// by Core and checked again on a repeat. Serialize by scope and inspection ID
/// before reading `existing`. Take the lock of every affected order in ID order, then
/// load `manifest` from the stored allocation and `stock` with its units, their
/// originals and every other replacement of those originals. Persist receipt,
/// stock and audit together and run [`activate_replacements`] for each affected
/// order in the same transaction.
///
/// A defective or missing replacement stays unreceived, without opening a
/// discrepancy on the original order. Its follow-up is at KEMXTRI's cost: revoke
/// the earlier UID on approval, give the follow-up unit the same
/// `storage_replacement` original and allocate it to its own shipment. That
/// shipment never goes to [`record_replacement_charge`]; the original is billed
/// with its first replacement shipment only. On a shipment that also carries order units of the
/// same item, allocate fit counts to the order units first.
pub fn record_replacement_receipt(
    request: ReplacementReceiptRequest,
    actor_may_receive: bool,
    received_at_ms: i64,
    existing: Option<&ReplacementReceipt>,
    manifest: &ReplacementManifest,
    stock: &mut BTreeMap<Uuid, StockUnit>,
) -> Result<ReplacementReceipt, StorageDamageError> {
    if !actor_may_receive {
        return Err(StorageDamageError::Forbidden);
    }
    if let Some(existing) = existing {
        return if existing.request == request {
            Ok(existing.clone())
        } else {
            Err(StorageDamageError::RetryConflict)
        };
    }
    if request.fit_unit_ids.is_empty()
        || manifest.shipment_id != request.shipment_id
        || manifest.scope != request.scope
        || !request.fit_unit_ids.is_subset(&manifest.unit_ids)
    {
        return Err(StorageDamageError::IneligibleReceipt);
    }

    let mut originals = BTreeSet::new();
    for id in &request.fit_unit_ids {
        let unit = stock.get(id).ok_or(StorageDamageError::IneligibleReceipt)?;
        let original_id = unit
            .storage_replacement
            .ok_or(StorageDamageError::IneligibleReceipt)?;
        let original_is_damaged = stock.get(&original_id).is_some_and(|original| {
            original.scope == unit.scope
                && original.order_id == unit.order_id
                && matches!(original.status, StockStatus::StorageDamaged { .. })
        });
        // One fit replacement per original, within this receipt and before it.
        // One in a revoked batch that is not usable stock (never released, or
        // marked revoked) frees the slot.
        if unit.id != *id
            || unit.scope != request.scope
            || unit.status != StockStatus::Inactive
            || unit.inspection_id.is_some()
            || !unit.qc_passed
            || unit.batch_revoked
            || !original_is_damaged
            || !originals.insert(original_id)
            || stock.values().any(|other| {
                let held = other.batch_revoked
                    && matches!(other.status, StockStatus::Inactive | StockStatus::Revoked);
                other.storage_replacement == Some(original_id)
                    && other.inspection_id.is_some()
                    && !held
            })
        {
            return Err(StorageDamageError::IneligibleReceipt);
        }
    }
    for id in &request.fit_unit_ids {
        stock
            .get_mut(id)
            .expect("validated stock row")
            .inspection_id = Some(request.inspection_id);
    }

    Ok(ReplacementReceipt {
        request,
        received_at_ms,
    })
}

/// The audit record of one release of replacement stock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementActivation {
    pub scope: StockScope,
    pub order_id: Uuid,
    /// The officer who recorded the receipt, or who confirmed the order.
    pub actor_id: Uuid,
    pub activated_at_ms: i64,
    pub unit_ids: BTreeSet<Uuid>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplacementRelease {
    /// The audit record, present when units changed.
    pub activation: Option<ReplacementActivation>,
    /// Received replacements kept out because their batch is revoked. Handle them
    /// separately.
    pub held_unit_ids: BTreeSet<Uuid>,
}

/// Release the received storage replacements of one order as stock. Call it under
/// the order lock from both triggers: the transaction that records a replacement
/// receipt and the one that stores the order's receipt confirmation. Read
/// `receipt_confirmed` from that stored confirmation. A replacement received
/// after confirmation therefore becomes stock with its receipt, without a new
/// six-digit code (ADR 0010).
///
/// It never fails the caller's transaction: units of a revoked batch are left
/// untouched and listed as held. Persist the audit record and the held list in
/// the same transaction. Replacements sit in their own batches, never in one with order
/// units: also activate each released unit's inactive credential and raise its
/// batch from QC-passed inactive if it is not active yet.
pub fn activate_replacements(
    scope: StockScope,
    order_id: Uuid,
    receipt_confirmed: bool,
    actor_id: Uuid,
    activated_at_ms: i64,
    stock: &mut BTreeMap<Uuid, StockUnit>,
) -> ReplacementRelease {
    let mut release = ReplacementRelease::default();
    if !receipt_confirmed {
        return release;
    }
    let mut unit_ids = BTreeSet::new();
    for (id, unit) in stock {
        if unit.scope != scope
            || unit.order_id != order_id
            || unit.storage_replacement.is_none()
            || unit.inspection_id.is_none()
            || unit.status != StockStatus::Inactive
        {
            continue;
        }
        if unit.batch_revoked {
            release.held_unit_ids.insert(*id);
        } else if unit.qc_passed {
            unit.status = StockStatus::Ready;
            unit_ids.insert(*id);
        }
    }
    release.activation = (!unit_ids.is_empty()).then_some(ReplacementActivation {
        scope,
        order_id,
        actor_id,
        activated_at_ms,
        unit_ids,
    });
    release
}
