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
    /// Not yet activated: the order still awaits receipt confirmation.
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
    pub status: StockStatus,
}

impl StockUnit {
    pub fn can_exchange(&self) -> bool {
        self.inspection_id.is_some() && self.uid.is_some() && self.status == StockStatus::Ready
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
}

/// Serialize the operation by scope and report ID before reading `existing`.
/// For a new report, lock the stock and credential rows against exchange and
/// revocation before reading `stock`. Persist the report uniquely in its scope.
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
