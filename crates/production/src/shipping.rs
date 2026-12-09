//! Shipment allocation and normalized carrier state for a single order.
//!
//! Core must supply an authorized scope and authoritative QC snapshots. Persist
//! changes atomically, with order-level serialization, before calling a carrier.

use std::collections::HashSet;
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderScope {
    pub organizer_id: String,
    pub activity_id: String,
    pub order_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QcStatus {
    Pending,
    Failed,
    Passed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QcBatch {
    pub scope: OrderScope,
    pub status: QcStatus,
    pub manifest: BatchManifest,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchManifest {
    pub batch_id: String,
    pub item_id: String,
    pub version: u32,
    pub units: Vec<Unit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub id: String,
    pub qr_uid: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AllocationRequest {
    pub actor_id: String,
    pub idempotency_key: String,
    pub shipment_id: String,
    pub delivery_note: String,
    pub batch_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShipmentManifest {
    pub shipment_id: String,
    pub delivery_note: String,
    // Each batch preserves its QC version and unit order. Count units per item
    // across its batches to obtain the quantity planned on this delivery note.
    pub batches: Vec<BatchManifest>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Booking {
    pub reference: String,
    pub courier: String,
    pub service: String,
    pub waybill: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookingOutcome {
    /// A definitive carrier result or authoritative reconciliation.
    NotBooked,
    Booked(Booking),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CarrierStatus {
    Scheduled,
    InTransit,
    Delivered,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackingEvent {
    pub id: String,
    pub booking_reference: String,
    pub waybill: String,
    pub courier: String,
    pub occurred_at: SystemTime,
    pub status: CarrierStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShipmentTracking<'a> {
    pub shipment_id: &'a str,
    pub state: ShipmentTrackingState<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShipmentTrackingState<'a> {
    Allocated,
    AwaitingBookingConfirmation,
    Booked {
        courier: &'a str,
        waybill: &'a str,
        carrier_status: CarrierStatus,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShippingError {
    ScopeMismatch,
    InvalidAllocation,
    AllocationConflict,
    IdempotencyConflict,
    BatchUnavailable,
    BatchNotPassed,
    ShipmentNotFound,
    InvalidAttempt,
    ReconciliationRequired,
    BookingConflict,
    /// Keep the event in the inbox and revalidate it after booking reconciliation.
    TrackingAwaitingBooking,
    TrackingMismatch,
    TrackingConflict,
}

#[derive(PartialEq, Eq)]
enum BookingState {
    Ready,
    Pending,
    Confirmed(Booking),
}

struct Shipment {
    actor_id: String,
    idempotency_key: String,
    manifest: ShipmentManifest,
    attempt: u32,
    booking: BookingState,
    tracking_events: Vec<TrackingEvent>,
}

pub struct OrderShipments {
    scope: OrderScope,
    shipments: Vec<Shipment>,
}

impl OrderShipments {
    pub fn new(scope: OrderScope) -> Self {
        Self {
            scope,
            shipments: Vec::new(),
        }
    }

    /// Allocate whole QC batches. A replay returns the original manifest even
    /// when the source QC snapshots are no longer available.
    pub fn allocate(
        &mut self,
        scope: &OrderScope,
        request: AllocationRequest,
        qc_batches: &[QcBatch],
    ) -> Result<ShipmentManifest, ShippingError> {
        self.check_scope(scope)?;
        let mut batch_ids = request.batch_ids;
        batch_ids.sort_unstable();
        if [
            &request.actor_id,
            &request.idempotency_key,
            &request.shipment_id,
            &request.delivery_note,
        ]
        .iter()
        .any(|id| id.trim().is_empty())
            || batch_ids.is_empty()
            || batch_ids.iter().any(|id| id.trim().is_empty())
            || batch_ids.windows(2).any(|pair| pair[0] == pair[1])
        {
            return Err(ShippingError::InvalidAllocation);
        }

        if let Some(previous) = self.shipments.iter().find(|shipment| {
            shipment.actor_id == request.actor_id
                && shipment.idempotency_key == request.idempotency_key
        }) {
            let manifest = &previous.manifest;
            if manifest.shipment_id != request.shipment_id
                || manifest.delivery_note != request.delivery_note
                || manifest
                    .batches
                    .iter()
                    .map(|batch| &batch.batch_id)
                    .ne(&batch_ids)
            {
                return Err(ShippingError::IdempotencyConflict);
            }
            return Ok(manifest.clone());
        }

        if self.shipments.iter().any(|shipment| {
            shipment.manifest.shipment_id == request.shipment_id
                || shipment.manifest.delivery_note == request.delivery_note
        }) {
            return Err(ShippingError::AllocationConflict);
        }

        let allocated = self
            .shipments
            .iter()
            .flat_map(|shipment| &shipment.manifest.batches);
        let mut used_units: HashSet<&str> = allocated
            .clone()
            .flat_map(|batch| batch.units.iter().map(|unit| unit.id.as_str()))
            .collect();
        let mut used_uids: HashSet<&str> = allocated
            .clone()
            .flat_map(|batch| batch.units.iter().filter_map(|unit| unit.qr_uid.as_deref()))
            .collect();
        let used_batches: HashSet<&str> = allocated.map(|batch| batch.batch_id.as_str()).collect();

        let mut manifests = Vec::with_capacity(batch_ids.len());
        for batch_id in &batch_ids {
            if used_batches.contains(batch_id.as_str()) {
                return Err(ShippingError::AllocationConflict);
            }
            let mut matches = qc_batches
                .iter()
                .filter(|batch| batch.scope == *scope && batch.manifest.batch_id == *batch_id);
            let batch = matches.next().ok_or(ShippingError::BatchUnavailable)?;
            if matches.next().is_some() {
                return Err(ShippingError::InvalidAllocation);
            }
            if batch.status != QcStatus::Passed {
                return Err(ShippingError::BatchNotPassed);
            }

            let manifest = &batch.manifest;
            if manifest.version == 0
                || manifest.item_id.trim().is_empty()
                || manifest.units.is_empty()
            {
                return Err(ShippingError::InvalidAllocation);
            }
            for unit in &manifest.units {
                if unit.id.trim().is_empty()
                    || unit
                        .qr_uid
                        .as_ref()
                        .is_some_and(|uid| uid.trim().is_empty())
                {
                    return Err(ShippingError::InvalidAllocation);
                }
                if !used_units.insert(&unit.id)
                    || unit
                        .qr_uid
                        .as_ref()
                        .is_some_and(|uid| !used_uids.insert(uid.as_str()))
                {
                    return Err(ShippingError::AllocationConflict);
                }
            }
            manifests.push(manifest.clone());
        }

        let manifest = ShipmentManifest {
            shipment_id: request.shipment_id,
            delivery_note: request.delivery_note,
            batches: manifests,
        };
        self.shipments.push(Shipment {
            actor_id: request.actor_id,
            idempotency_key: request.idempotency_key,
            manifest: manifest.clone(),
            attempt: 0,
            booking: BookingState::Ready,
            tracking_events: Vec::new(),
        });
        Ok(manifest)
    }

    /// Claim the next numbered attempt. Only a new claim returns true. A
    /// timeout leaves the claim pending until the same attempt is reconciled.
    pub fn claim_booking_attempt(
        &mut self,
        scope: &OrderScope,
        shipment_id: &str,
        attempt: u32,
    ) -> Result<bool, ShippingError> {
        let index = self.shipment_index(scope, shipment_id)?;
        let shipment = &mut self.shipments[index];
        if attempt == 0 {
            return Err(ShippingError::InvalidAttempt);
        }
        if attempt <= shipment.attempt {
            return Ok(false);
        }
        if shipment.attempt.checked_add(1) != Some(attempt) {
            return Err(ShippingError::InvalidAttempt);
        }
        match shipment.booking {
            BookingState::Pending => return Err(ShippingError::ReconciliationRequired),
            BookingState::Confirmed(_) => return Err(ShippingError::BookingConflict),
            BookingState::Ready => {}
        }
        shipment.attempt = attempt;
        shipment.booking = BookingState::Pending;
        Ok(true)
    }

    pub fn record_booking_outcome(
        &mut self,
        scope: &OrderScope,
        shipment_id: &str,
        attempt: u32,
        outcome: BookingOutcome,
    ) -> Result<bool, ShippingError> {
        let index = self.shipment_index(scope, shipment_id)?;
        if attempt == 0 || attempt != self.shipments[index].attempt {
            return Err(ShippingError::InvalidAttempt);
        }
        let next = match outcome {
            BookingOutcome::NotBooked => BookingState::Ready,
            BookingOutcome::Booked(booking) => {
                if [
                    &booking.reference,
                    &booking.courier,
                    &booking.service,
                    &booking.waybill,
                ]
                .iter()
                .any(|id| id.trim().is_empty())
                {
                    return Err(ShippingError::BookingConflict);
                }
                BookingState::Confirmed(booking)
            }
        };
        let current = &self.shipments[index].booking;
        if *current == next {
            return Ok(false);
        }
        if *current != BookingState::Pending {
            return Err(ShippingError::BookingConflict);
        }
        if let BookingState::Confirmed(booking) = &next
            && self.shipments.iter().any(|other| {
                matches!(&other.booking, BookingState::Confirmed(existing)
                    if existing.reference == booking.reference
                        || (existing.courier == booking.courier && existing.waybill == booking.waybill))
            })
        {
            return Err(ShippingError::BookingConflict);
        }

        self.shipments[index].booking = next;
        Ok(true)
    }

    pub fn record_tracking(
        &mut self,
        scope: &OrderScope,
        shipment_id: &str,
        event: TrackingEvent,
    ) -> Result<bool, ShippingError> {
        let index = self.shipment_index(scope, shipment_id)?;
        let shipment = &mut self.shipments[index];
        if event.id.trim().is_empty() {
            return Err(ShippingError::TrackingConflict);
        }
        match &shipment.booking {
            BookingState::Pending => return Err(ShippingError::TrackingAwaitingBooking),
            BookingState::Confirmed(booking)
                if booking.reference == event.booking_reference
                    && booking.waybill == event.waybill
                    && booking.courier == event.courier => {}
            _ => return Err(ShippingError::TrackingMismatch),
        }
        if let Some(previous) = shipment
            .tracking_events
            .iter()
            .find(|previous| previous.id == event.id)
        {
            return if *previous == event {
                Ok(false)
            } else {
                Err(ShippingError::TrackingConflict)
            };
        }
        shipment.tracking_events.push(event);
        Ok(true)
    }

    pub fn tracking(&self, scope: &OrderScope) -> Result<Vec<ShipmentTracking<'_>>, ShippingError> {
        self.check_scope(scope)?;
        Ok(self
            .shipments
            .iter()
            .map(|shipment| ShipmentTracking {
                shipment_id: &shipment.manifest.shipment_id,
                state: match &shipment.booking {
                    BookingState::Ready => ShipmentTrackingState::Allocated,
                    BookingState::Pending => ShipmentTrackingState::AwaitingBookingConfirmation,
                    BookingState::Confirmed(booking) => ShipmentTrackingState::Booked {
                        courier: &booking.courier,
                        waybill: &booking.waybill,
                        carrier_status: shipment
                            .tracking_events
                            .iter()
                            .map(|event| event.status)
                            .max()
                            .unwrap_or(CarrierStatus::Scheduled),
                    },
                },
            })
            .collect())
    }

    pub fn manifest(
        &self,
        scope: &OrderScope,
        shipment_id: &str,
    ) -> Result<&ShipmentManifest, ShippingError> {
        Ok(&self.shipments[self.shipment_index(scope, shipment_id)?].manifest)
    }

    pub fn tracking_history(
        &self,
        scope: &OrderScope,
        shipment_id: &str,
    ) -> Result<&[TrackingEvent], ShippingError> {
        Ok(&self.shipments[self.shipment_index(scope, shipment_id)?].tracking_events)
    }

    fn check_scope(&self, scope: &OrderScope) -> Result<(), ShippingError> {
        if self.scope != *scope {
            return Err(ShippingError::ScopeMismatch);
        }
        Ok(())
    }

    fn shipment_index(
        &self,
        scope: &OrderScope,
        shipment_id: &str,
    ) -> Result<usize, ShippingError> {
        self.check_scope(scope)?;
        self.shipments
            .iter()
            .position(|shipment| shipment.manifest.shipment_id == shipment_id)
            .ok_or(ShippingError::ShipmentNotFound)
    }
}
