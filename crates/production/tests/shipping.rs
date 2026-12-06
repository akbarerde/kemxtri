use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime};

use kemxtri_production::shipping::{
    AllocationRequest, BatchManifest, Booking, BookingOutcome, CarrierStatus, OrderScope,
    OrderShipments, QcBatch, QcStatus, ShipmentTrackingState, ShippingError, TrackingEvent, Unit,
};

fn scope() -> OrderScope {
    OrderScope {
        organizer_id: "org-synth".into(),
        activity_id: "activity-synth".into(),
        order_id: "order-synth".into(),
    }
}

fn batches() -> Vec<QcBatch> {
    [
        (
            "batch-a",
            "item-qr",
            2,
            &[("unit-a", Some("000001")), ("unit-b", Some("000002"))][..],
        ),
        ("batch-b", "item-qr", 1, &[("unit-c", Some("000003"))][..]),
        ("batch-c", "item-plain", 1, &[("unit-d", None)][..]),
    ]
    .into_iter()
    .map(|(batch, item, version, units)| QcBatch {
        scope: scope(),
        status: QcStatus::Passed,
        manifest: BatchManifest {
            batch_id: batch.into(),
            item_id: item.into(),
            version,
            units: units
                .iter()
                .map(|(id, uid)| Unit {
                    id: (*id).into(),
                    qr_uid: uid.map(str::to_owned),
                })
                .collect(),
        },
    })
    .collect()
}

fn request(number: u8, batches: &[&str]) -> AllocationRequest {
    AllocationRequest {
        actor_id: "operator-synth".into(),
        idempotency_key: format!("allocate-{number}"),
        shipment_id: format!("shipment-{number}"),
        delivery_note: format!("note-{number}"),
        batch_ids: batches.iter().map(|id| (*id).into()).collect(),
    }
}

fn booking(number: u8) -> Booking {
    Booking {
        reference: format!("booking-{number}"),
        courier: "courier-synth".into(),
        service: "service-synth".into(),
        waybill: format!("waybill-{number}"),
    }
}

fn event(booking: &Booking, id: &str, seconds: u64, status: CarrierStatus) -> TrackingEvent {
    TrackingEvent {
        id: id.into(),
        booking_reference: booking.reference.clone(),
        waybill: booking.waybill.clone(),
        courier: booking.courier.clone(),
        occurred_at: SystemTime::UNIX_EPOCH + Duration::from_secs(seconds),
        status,
    }
}

#[test]
fn split_order_preserves_qc_manifests_and_stable_delivery_notes() {
    let scope = scope();
    let fixture = batches();
    let mut order = OrderShipments::new(scope.clone());
    let first = order
        .allocate(&scope, request(1, &["batch-a"]), &fixture)
        .unwrap();
    let mut reused_note = request(3, &["batch-b"]);
    reused_note.delivery_note = first.delivery_note.clone();
    assert_eq!(
        order.allocate(&scope, reused_note, &fixture),
        Err(ShippingError::AllocationConflict)
    );
    let second = order
        .allocate(&scope, request(2, &["batch-c", "batch-b"]), &fixture)
        .unwrap();

    assert_eq!(first.delivery_note, "note-1");
    assert_eq!(first.batches, [fixture[0].manifest.clone()]);
    assert_eq!(second.delivery_note, "note-2");
    assert_eq!(
        second.batches,
        [fixture[1].manifest.clone(), fixture[2].manifest.clone()]
    );
    assert_eq!(
        first.batches[0].units.len() + second.batches[0].units.len(),
        3
    );
    assert_eq!(first.batches[0].units[0].qr_uid.as_deref(), Some("000001"));
    assert_eq!(second.batches[1].units[0].qr_uid, None);
    assert_eq!(order.manifest(&scope, "shipment-1"), Ok(&first));
    assert_eq!(
        order.allocate(&scope, request(2, &["batch-b", "batch-c"]), &[]),
        Ok(second)
    );

    assert_eq!(
        order.allocate(&scope, request(2, &["batch-b"]), &fixture),
        Err(ShippingError::IdempotencyConflict)
    );
    assert_eq!(
        order.allocate(&scope, request(3, &["batch-a"]), &fixture),
        Err(ShippingError::AllocationConflict)
    );
    assert_eq!(order.tracking(&scope).unwrap().len(), 2);
}

#[test]
fn invalid_batch_or_duplicate_unit_never_leaves_a_partial_allocation() {
    let scope = scope();
    let mut fixture = batches();
    let mut order = OrderShipments::new(scope.clone());
    for blocked in [QcStatus::Pending, QcStatus::Failed] {
        fixture[1].status = blocked;
        assert_eq!(
            order.allocate(&scope, request(1, &["batch-a", "batch-b"]), &fixture),
            Err(ShippingError::BatchNotPassed),
        );
        assert!(order.tracking(&scope).unwrap().is_empty());
    }
    fixture[1].status = QcStatus::Passed;
    fixture[1].manifest.units[0].id = fixture[0].manifest.units[0].id.clone();
    assert_eq!(
        order.allocate(&scope, request(1, &["batch-a", "batch-b"]), &fixture),
        Err(ShippingError::AllocationConflict),
    );
    assert!(order.tracking(&scope).unwrap().is_empty());

    let mut fixture = batches();
    order
        .allocate(&scope, request(1, &["batch-a"]), &fixture)
        .unwrap();
    fixture[1].manifest.units[0].qr_uid = fixture[0].manifest.units[0].qr_uid.clone();
    assert_eq!(
        order.allocate(&scope, request(2, &["batch-b", "batch-c"]), &fixture),
        Err(ShippingError::AllocationConflict),
    );
    assert_eq!(order.tracking(&scope).unwrap().len(), 1);
    order
        .allocate(&scope, request(2, &["batch-c"]), &fixture)
        .unwrap();
}

#[test]
fn booking_timeout_reuses_the_attempt_until_reconciled() {
    let scope = scope();
    let mut order = OrderShipments::new(scope.clone());
    order
        .allocate(&scope, request(1, &["batch-a"]), &batches())
        .unwrap();
    order
        .allocate(&scope, request(2, &["batch-b"]), &batches())
        .unwrap();
    assert_eq!(
        order.tracking(&scope).unwrap()[0].state,
        ShipmentTrackingState::Allocated
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-1", 1),
        Ok(true)
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-1", 1),
        Ok(false)
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-1", 2),
        Err(ShippingError::ReconciliationRequired),
    );
    assert_eq!(
        order.tracking(&scope).unwrap()[0].state,
        ShipmentTrackingState::AwaitingBookingConfirmation
    );

    // Authoritative reconciliation finds the original booking after timeout.
    let confirmed = BookingOutcome::Booked(booking(1));
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-1", 1, confirmed.clone()),
        Ok(true)
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-1", 1, confirmed.clone()),
        Ok(false)
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-1", 2),
        Err(ShippingError::BookingConflict)
    );
    assert_eq!(
        order.tracking(&scope).unwrap()[0].state,
        ShipmentTrackingState::Booked {
            courier: "courier-synth",
            waybill: "waybill-1",
            carrier_status: CarrierStatus::Scheduled,
        }
    );

    // A different shipment can retry only after definitive absence.
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-2", 1),
        Ok(true)
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-2", 1, BookingOutcome::NotBooked),
        Ok(true)
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-2", 1, BookingOutcome::NotBooked),
        Ok(false)
    );
    assert_eq!(
        order.tracking(&scope).unwrap()[1].state,
        ShipmentTrackingState::Allocated
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-2", 1),
        Ok(false)
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-2", 2),
        Ok(true)
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-2", 1, BookingOutcome::NotBooked),
        Err(ShippingError::InvalidAttempt)
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-2", 2, confirmed),
        Err(ShippingError::BookingConflict)
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-2", 2, BookingOutcome::Booked(booking(2))),
        Ok(true)
    );
    assert_eq!(
        order.tracking(&scope).unwrap()[1].state,
        ShipmentTrackingState::Booked {
            courier: "courier-synth",
            waybill: "waybill-2",
            carrier_status: CarrierStatus::Scheduled,
        }
    );
}

#[test]
fn tracking_can_be_retried_after_booking_reconciliation() {
    let scope = scope();
    let mut order = OrderShipments::new(scope.clone());
    order
        .allocate(&scope, request(1, &["batch-a"]), &batches())
        .unwrap();
    let valid = event(&booking(1), "transit", 60, CarrierStatus::InTransit);
    let foreign = event(&booking(2), "transit-2", 60, CarrierStatus::InTransit);
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", valid.clone()),
        Err(ShippingError::TrackingMismatch)
    );
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-1", 1),
        Ok(true)
    );
    for update in [&valid, &foreign] {
        assert_eq!(
            order.record_tracking(&scope, "shipment-1", update.clone()),
            Err(ShippingError::TrackingAwaitingBooking)
        );
    }
    assert!(
        order
            .tracking_history(&scope, "shipment-1")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        order.record_booking_outcome(&scope, "shipment-1", 1, BookingOutcome::Booked(booking(1))),
        Ok(true)
    );
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", valid.clone()),
        Ok(true)
    );
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", valid),
        Ok(false)
    );
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", foreign),
        Err(ShippingError::TrackingMismatch)
    );
    assert!(matches!(
        order.tracking(&scope).unwrap()[0].state,
        ShipmentTrackingState::Booked {
            carrier_status: CarrierStatus::InTransit,
            ..
        }
    ));
}

#[test]
fn tracking_history_dedupes_and_never_regresses_carrier_status() {
    let scope = scope();
    let mut order = OrderShipments::new(scope.clone());
    for (number, batch) in [(1, "batch-a"), (2, "batch-b")] {
        order
            .allocate(&scope, request(number, &[batch]), &batches())
            .unwrap();
        let shipment_id = format!("shipment-{number}");
        order
            .claim_booking_attempt(&scope, &shipment_id, 1)
            .unwrap();
        order
            .record_booking_outcome(
                &scope,
                &shipment_id,
                1,
                BookingOutcome::Booked(booking(number)),
            )
            .unwrap();
    }

    let timeline = order.tracking(&scope).unwrap();
    assert!(timeline.iter().all(|entry| matches!(
        entry.state,
        ShipmentTrackingState::Booked {
            carrier_status: CarrierStatus::Scheduled,
            ..
        }
    )));
    let second = event(&booking(2), "transit", 60, CarrierStatus::InTransit);
    assert_eq!(
        order.record_tracking(&scope, "shipment-2", second.clone()),
        Ok(true)
    );
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", second),
        Err(ShippingError::TrackingMismatch)
    );

    let delivered = event(&booking(1), "delivered", 90, CarrierStatus::Delivered);
    let delayed = event(&booking(1), "transit", 50, CarrierStatus::InTransit);
    let stale_status = event(&booking(1), "stale-status", 100, CarrierStatus::Scheduled);
    for update in [&delivered, &delayed, &stale_status] {
        assert_eq!(
            order.record_tracking(&scope, "shipment-1", update.clone()),
            Ok(true)
        );
    }
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", delivered.clone()),
        Ok(false)
    );
    let mut conflict = delivered.clone();
    conflict.status = CarrierStatus::Scheduled;
    assert_eq!(
        order.record_tracking(&scope, "shipment-1", conflict),
        Err(ShippingError::TrackingConflict)
    );
    assert_eq!(
        order.tracking_history(&scope, "shipment-1"),
        Ok([delivered, delayed, stale_status].as_slice())
    );
    let timeline = order.tracking(&scope).unwrap();
    assert!(matches!(
        timeline[0].state,
        ShipmentTrackingState::Booked {
            carrier_status: CarrierStatus::Delivered,
            ..
        }
    ));
    assert!(matches!(
        timeline[1].state,
        ShipmentTrackingState::Booked {
            carrier_status: CarrierStatus::InTransit,
            ..
        }
    ));
}

#[test]
fn order_activity_and_organizer_are_all_checked_before_replay_or_lookup() {
    let scope = scope();
    let mut order = OrderShipments::new(scope.clone());
    let mut fixture = batches();
    order
        .allocate(&scope, request(1, &["batch-a"]), &fixture)
        .unwrap();
    for foreign in [
        OrderScope {
            organizer_id: "org-other".into(),
            ..scope.clone()
        },
        OrderScope {
            activity_id: "activity-other".into(),
            ..scope.clone()
        },
        OrderScope {
            order_id: "order-other".into(),
            ..scope.clone()
        },
    ] {
        assert_eq!(
            order.allocate(&foreign, request(1, &["batch-a"]), &[]),
            Err(ShippingError::ScopeMismatch)
        );
        assert_eq!(order.tracking(&foreign), Err(ShippingError::ScopeMismatch));
        assert_eq!(
            order.manifest(&foreign, "shipment-1"),
            Err(ShippingError::ScopeMismatch)
        );
        assert_eq!(
            order.claim_booking_attempt(&foreign, "shipment-1", 1),
            Err(ShippingError::ScopeMismatch)
        );
        assert_eq!(
            order.record_booking_outcome(&foreign, "shipment-1", 1, BookingOutcome::NotBooked),
            Err(ShippingError::ScopeMismatch)
        );
        assert_eq!(
            order.record_tracking(
                &foreign,
                "shipment-1",
                event(&booking(1), "transit", 30, CarrierStatus::InTransit)
            ),
            Err(ShippingError::ScopeMismatch),
        );
        assert_eq!(
            order.tracking_history(&foreign, "shipment-1"),
            Err(ShippingError::ScopeMismatch)
        );
        fixture[1].scope = foreign;
        assert_eq!(
            order.allocate(&scope, request(2, &["batch-b"]), &fixture),
            Err(ShippingError::BatchUnavailable)
        );
    }
    assert_eq!(order.tracking(&scope).unwrap().len(), 1);
    assert_eq!(
        order.claim_booking_attempt(&scope, "shipment-1", 1),
        Ok(true)
    );
}

#[test]
fn serialized_concurrent_requests_can_allocate_a_batch_only_once() {
    let scope = scope();
    let fixture = batches();
    let order = Mutex::new(OrderShipments::new(scope.clone()));
    let results = thread::scope(|threads| {
        let first = threads.spawn(|| {
            order
                .lock()
                .unwrap()
                .allocate(&scope, request(1, &["batch-a"]), &fixture)
        });
        let second = threads.spawn(|| {
            order
                .lock()
                .unwrap()
                .allocate(&scope, request(2, &["batch-a"]), &fixture)
        });
        [first.join().unwrap(), second.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert!(results.contains(&Err(ShippingError::AllocationConflict)));
    assert_eq!(
        order.into_inner().unwrap().tracking(&scope).unwrap().len(),
        1
    );
}
