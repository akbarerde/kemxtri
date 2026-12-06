use std::collections::{BTreeMap, BTreeSet};

use kemxtri_kernel::uuid::Uuid;
use kemxtri_organizer_core::storage_damage::{
    DamageReport, DamageReportRequest, ReplacementActivation, ReplacementManifest,
    ReplacementReceiptRequest, ReplacementRelease, ReplacementShipment, ReplacementShipping,
    StockScope, StockStatus, StockUnit, StorageDamageError, activate_replacements, record_damage,
    record_replacement_charge, record_replacement_receipt,
};

fn id(value: u128) -> Uuid {
    Uuid::from_u128(value)
}

fn unit(number: u128) -> StockUnit {
    StockUnit {
        id: id(number),
        scope: StockScope {
            organizer_id: id(201),
            activity_id: id(202),
        },
        order_id: id(203),
        inspection_id: Some(id(204)),
        uid: Some(format!("FIX{number:04}")),
        qc_passed: true,
        batch_revoked: false,
        storage_replacement: None,
        status: StockStatus::Ready,
    }
}

/// A shipped replacement for `original` that has not been received yet.
fn replacement(number: u128, original: u128) -> StockUnit {
    StockUnit {
        inspection_id: None,
        storage_replacement: Some(id(original)),
        status: StockStatus::Inactive,
        ..unit(number)
    }
}

fn manifest(unit_ids: impl IntoIterator<Item = u128>) -> ReplacementManifest {
    ReplacementManifest {
        shipment_id: id(207),
        scope: unit(1).scope,
        unit_ids: unit_ids.into_iter().map(id).collect(),
    }
}

fn receipt(unit_ids: impl IntoIterator<Item = u128>) -> ReplacementReceiptRequest {
    ReplacementReceiptRequest {
        inspection_id: id(211),
        shipment_id: id(207),
        scope: unit(1).scope,
        actor_id: id(212),
        fit_unit_ids: unit_ids.into_iter().map(id).collect(),
    }
}

fn activate(confirmed: bool, stock: &mut BTreeMap<Uuid, StockUnit>) -> ReplacementRelease {
    let original = unit(1);
    activate_replacements(
        original.scope,
        original.order_id,
        confirmed,
        id(218),
        50,
        stock,
    )
}

/// The result `activate` returns when it releases these units and holds none.
fn released(unit_ids: impl IntoIterator<Item = u128>) -> ReplacementRelease {
    ReplacementRelease {
        activation: Some(ReplacementActivation {
            scope: unit(1).scope,
            order_id: unit(1).order_id,
            actor_id: id(218),
            activated_at_ms: 50,
            unit_ids: unit_ids.into_iter().map(id).collect(),
        }),
        held_unit_ids: BTreeSet::new(),
    }
}

fn damage(unit_ids: impl IntoIterator<Item = u128>) -> DamageReportRequest {
    DamageReportRequest {
        id: id(205),
        scope: unit(1).scope,
        actor_id: id(206),
        unit_ids: unit_ids.into_iter().map(id).collect(),
        reason: "Synthetic torn wristbands".to_owned(),
    }
}

fn shipment(shipping: ReplacementShipping) -> ReplacementShipment {
    ReplacementShipment {
        id: id(207),
        scope: unit(1).scope,
        unit_prices_rp: BTreeMap::from([(id(1), 2_500), (id(2), 3_000)]),
        shipping,
    }
}

fn stock(count: u128) -> BTreeMap<Uuid, StockUnit> {
    (1..=count)
        .map(|number| (id(number), unit(number)))
        .collect()
}

fn two_damaged() -> DamageReport {
    record_damage(damage([1, 2]), 10, None, &mut stock(2)).unwrap()
}

#[test]
fn uat_039_two_damaged_uid_codes_stay_out_of_exchange_after_retry() {
    let mut stock = stock(100);
    let exchangeable =
        |stock: &BTreeMap<_, StockUnit>| stock.values().filter(|unit| unit.can_exchange()).count();
    assert_eq!(exchangeable(&stock), 100);

    let report = record_damage(damage([1, 2]), 10, None, &mut stock).unwrap();
    assert_eq!(exchangeable(&stock), 98);
    assert_eq!(report.reported_at_ms, 10);
    assert_eq!(report.request.actor_id, damage([]).actor_id);
    for number in [1, 2] {
        let original = unit(number);
        let recorded = &report.units[&original.id];
        assert_eq!(recorded.uid, original.uid);
        assert_eq!(recorded.order_id, original.order_id);
        assert_eq!(Some(recorded.inspection_id), original.inspection_id);
        let scanned = stock
            .values()
            .find(|unit| unit.uid == original.uid)
            .unwrap();
        assert!(!scanned.can_exchange());
        assert_eq!(
            scanned.status,
            StockStatus::StorageDamaged {
                report_id: report.request.id
            }
        );
    }

    let mut allocations = BTreeMap::new();
    let billed = record_replacement_charge(
        shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 }),
        id(208),
        20,
        None,
        std::slice::from_ref(&report),
        &mut allocations,
    )
    .unwrap();
    assert_eq!(billed.total_rp, 45_500);
    assert_eq!(allocations.len(), 2);
    assert_eq!(
        record_damage(damage([2, 1, 1]), 30, Some(&report), &mut stock),
        Ok(report.clone())
    );
    assert_eq!(exchangeable(&stock), 98);

    let mut changed_payload = damage([1]);
    assert_eq!(
        record_damage(changed_payload.clone(), 40, Some(&report), &mut stock),
        Err(StorageDamageError::RetryConflict)
    );
    changed_payload.id = id(209);
    assert_eq!(
        record_damage(changed_payload, 40, None, &mut stock),
        Err(StorageDamageError::IneligibleUnit)
    );
    assert_eq!(exchangeable(&stock), 98);
}

#[test]
fn ineligible_units_do_not_remove_other_stock_or_create_a_report() {
    for ineligible in [
        StockUnit {
            status: StockStatus::Exchanged,
            ..unit(2)
        },
        StockUnit {
            status: StockStatus::Revoked,
            ..unit(2)
        },
        StockUnit {
            status: StockStatus::StorageDamaged { report_id: id(998) },
            ..unit(2)
        },
        StockUnit {
            inspection_id: None,
            ..unit(2)
        },
        StockUnit {
            batch_revoked: true,
            ..unit(2)
        },
        StockUnit {
            scope: StockScope {
                organizer_id: id(999),
                ..unit(2).scope
            },
            ..unit(2)
        },
        StockUnit {
            scope: StockScope {
                activity_id: id(999),
                ..unit(2).scope
            },
            ..unit(2)
        },
    ] {
        let mut stock = BTreeMap::from([(id(1), unit(1)), (id(2), ineligible)]);
        let before = stock.clone();
        assert_eq!(
            record_damage(damage([1, 2]), 10, None, &mut stock),
            Err(StorageDamageError::IneligibleUnit)
        );
        assert_eq!(stock, before);
    }
    let mut stock = stock(1);
    assert_eq!(
        record_damage(damage([1, 2]), 10, None, &mut stock),
        Err(StorageDamageError::IneligibleUnit)
    );
    assert!(stock[&id(1)].can_exchange());
    assert_eq!(
        record_damage(damage([]), 10, None, &mut stock),
        Err(StorageDamageError::InvalidReport)
    );
}

#[test]
fn received_non_qr_unit_can_be_reported_by_internal_id() {
    let mut stock = stock(1);
    stock.get_mut(&id(1)).unwrap().uid = None;
    assert!(!stock[&id(1)].can_exchange());
    let result = record_damage(damage([1]), 10, None, &mut stock).unwrap();
    assert_eq!(result.units[&id(1)].uid, None);
    assert_eq!(
        stock[&id(1)].status,
        StockStatus::StorageDamaged {
            report_id: result.request.id
        }
    );
}

#[test]
fn charge_bills_actual_shipping_once_and_replays_the_original_amount() {
    let report = two_damaged();
    let reports = std::slice::from_ref(&report);
    for (shipping, expected_rp) in [
        (ReplacementShipping::Dedicated { actual_rp: 40_000 }, 40_000),
        (
            ReplacementShipping::Combined {
                without_rp: 25_000,
                with_rp: 35_000,
            },
            10_000,
        ),
        (
            ReplacementShipping::Combined {
                without_rp: 25_000,
                with_rp: 25_000,
            },
            0,
        ),
        (
            ReplacementShipping::Combined {
                without_rp: 25_000,
                with_rp: 20_000,
            },
            0,
        ),
    ] {
        let mut allocations = BTreeMap::new();
        let planned = shipment(shipping);
        let billed = record_replacement_charge(
            planned.clone(),
            id(208),
            20,
            None,
            reports,
            &mut allocations,
        )
        .unwrap();
        assert_eq!(billed.shipping_rp, expected_rp);
        assert_eq!(billed.total_rp, 5_500 + expected_rp);
        assert_eq!(billed.shipment, planned);
        assert_eq!(billed.actor_id, id(208));
        assert_eq!(
            billed.report_ids_by_unit,
            BTreeMap::from([(id(1), report.request.id), (id(2), report.request.id)])
        );
        assert_eq!(billed.recorded_at_ms, 20);
        let saved_allocations = allocations.clone();
        // A courier rebooking re-quotes prices and rates: the stored charge wins.
        let mut requoted = planned.clone();
        requoted.unit_prices_rp.insert(id(1), 9_999);
        requoted.shipping = ReplacementShipping::Dedicated { actual_rp: 99_000 };
        for repeat in [planned.clone(), requoted] {
            assert_eq!(
                record_replacement_charge(
                    repeat,
                    id(210),
                    30,
                    Some(&billed),
                    &[],
                    &mut allocations
                ),
                Ok(billed.clone())
            );
        }
        let mut fewer_units = planned.clone();
        fewer_units.unit_prices_rp.remove(&id(1));
        let mut other_scope = planned.clone();
        other_scope.scope.activity_id = id(999);
        for changed in [fewer_units, other_scope] {
            assert_eq!(
                record_replacement_charge(
                    changed,
                    id(208),
                    30,
                    Some(&billed),
                    reports,
                    &mut allocations
                ),
                Err(StorageDamageError::RetryConflict)
            );
        }
        let other_shipment = ReplacementShipment {
            id: id(209),
            ..planned
        };
        assert_eq!(
            record_replacement_charge(other_shipment, id(208), 30, None, reports, &mut allocations),
            Err(StorageDamageError::IneligibleReplacement)
        );
        assert_eq!(allocations, saved_allocations);
    }
}

#[test]
fn only_units_of_the_stored_shipment_are_billed() {
    let reports = [two_damaged()];
    let mut planned = shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 });
    planned.unit_prices_rp.remove(&id(2));
    let mut allocations = BTreeMap::new();
    let billed =
        record_replacement_charge(planned, id(208), 20, None, &reports, &mut allocations).unwrap();
    assert_eq!(billed.total_rp, 42_500);
    assert_eq!(allocations, BTreeMap::from([(id(1), id(207))]));
}

#[test]
fn storage_damage_before_confirmation_keeps_receipt_complete_and_bills_separately() {
    let mut stock = stock(3);
    for unit in stock.values_mut() {
        unit.status = StockStatus::Inactive;
    }
    stock.get_mut(&id(3)).unwrap().inspection_id = None;
    assert_eq!(
        record_damage(damage([3]), 10, None, &mut stock),
        Err(StorageDamageError::IneligibleUnit)
    );
    // The later shipment arrives and unit 3 is accepted in good condition.
    stock.get_mut(&id(3)).unwrap().inspection_id = unit(3).inspection_id;
    let report = record_damage(damage([1]), 10, None, &mut stock).unwrap();
    // Receipt stays complete: damage keeps the good-receipt record.
    assert!(stock.values().all(|unit| unit.inspection_id.is_some()));
    // The replacement is billed on its own, before the order is confirmed.
    let mut planned = shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 });
    planned.unit_prices_rp.remove(&id(2));
    let billed = record_replacement_charge(
        planned,
        id(208),
        20,
        None,
        std::slice::from_ref(&report),
        &mut BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(billed.total_rp, 42_500);
    // Stand-in for the F04-07 activation, which promotes inactive units only.
    for unit in stock.values_mut() {
        if unit.status == StockStatus::Inactive && unit.inspection_id.is_some() {
            unit.status = StockStatus::Ready;
        }
    }
    assert!(!stock[&id(1)].can_exchange());
    assert!(stock[&id(2)].can_exchange());
    assert!(stock[&id(3)].can_exchange());
    assert_eq!(
        stock[&id(1)].status,
        StockStatus::StorageDamaged {
            report_id: report.request.id
        }
    );
}

#[test]
fn charge_can_combine_reports_and_leave_other_units_unallocated() {
    let mut stock = stock(3);
    let first = record_damage(damage([1, 3]), 10, None, &mut stock).unwrap();
    let second_request = DamageReportRequest {
        id: id(209),
        ..damage([2])
    };
    let second = record_damage(second_request, 11, None, &mut stock).unwrap();
    let mut allocations = BTreeMap::new();
    let reports = [first, second];
    let billed = record_replacement_charge(
        shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 }),
        id(208),
        20,
        None,
        &reports,
        &mut allocations,
    )
    .unwrap();
    assert_eq!(billed.report_ids_by_unit[&id(1)], reports[0].request.id);
    assert_eq!(billed.report_ids_by_unit[&id(2)], reports[1].request.id);
    assert_eq!(
        allocations.keys().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([id(1), id(2)])
    );
    assert!(!stock[&id(3)].can_exchange());
}

#[test]
fn invalid_charge_leaves_allocations_untouched() {
    let reports = [two_damaged()];
    let mut allocations = BTreeMap::new();
    let valid = shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 });
    let bill = |planned: ReplacementShipment, allocations: &mut _| {
        record_replacement_charge(planned, id(208), 20, None, &reports, allocations)
    };
    let mut unreported = valid.clone();
    unreported.unit_prices_rp.insert(id(3), 3_500);
    let mut other_scope = valid.clone();
    other_scope.scope.activity_id = id(999);
    let mut empty = valid.clone();
    empty.unit_prices_rp.clear();
    for planned in [unreported, other_scope, empty] {
        assert_eq!(
            bill(planned, &mut allocations),
            Err(StorageDamageError::IneligibleReplacement)
        );
    }
    let mut negative_price = valid.clone();
    negative_price.unit_prices_rp.insert(id(2), -1);
    let bad_shipping = [
        ReplacementShipping::Dedicated { actual_rp: -1 },
        ReplacementShipping::Dedicated {
            actual_rp: i64::MAX,
        },
        ReplacementShipping::Combined {
            without_rp: -1,
            with_rp: 2,
        },
    ]
    .map(|shipping| ReplacementShipment {
        shipping,
        ..valid.clone()
    });
    for planned in bad_shipping.into_iter().chain([negative_price]) {
        assert_eq!(
            bill(planned, &mut allocations),
            Err(StorageDamageError::InvalidAmount)
        );
    }
    assert!(allocations.is_empty());
}

#[test]
fn replacement_arriving_before_confirmation_waits_for_it() {
    let mut stock = stock(2);
    for unit in stock.values_mut() {
        unit.status = StockStatus::Inactive;
    }
    record_damage(damage([1]), 10, None, &mut stock).unwrap();
    stock.insert(id(101), replacement(101, 1));
    let carried = manifest([101]);
    let received =
        record_replacement_receipt(receipt([101]), true, 20, None, &carried, &mut stock).unwrap();
    assert_eq!(
        record_replacement_receipt(
            receipt([101]),
            true,
            25,
            Some(&received),
            &carried,
            &mut stock
        ),
        Ok(received.clone())
    );

    assert_eq!(activate(false, &mut stock), ReplacementRelease::default());
    assert!(!stock[&id(101)].can_exchange());
    // It stays marked, so the original order still counts exactly its own units.
    let counted = stock
        .values()
        .filter(|unit| unit.storage_replacement.is_none() && unit.inspection_id.is_some())
        .count();
    assert_eq!(counted, 2);

    assert_eq!(activate(true, &mut stock), released([101]));
    assert!(stock[&id(101)].can_exchange());
    assert!(!stock[&id(1)].can_exchange());
    // Order units are left to the order confirmation.
    assert_eq!(stock[&id(2)].status, StockStatus::Inactive);
    assert_eq!(activate(true, &mut stock), ReplacementRelease::default());
}

#[test]
fn replacements_after_confirmation_restore_stock_once() {
    let mut stock = stock(100);
    let exchangeable =
        |stock: &BTreeMap<_, StockUnit>| stock.values().filter(|unit| unit.can_exchange()).count();
    record_damage(damage([1, 2]), 10, None, &mut stock).unwrap();
    stock.insert(id(101), replacement(101, 1));
    stock.insert(id(102), replacement(102, 2));
    let carried = manifest([101, 102]);
    assert_eq!(exchangeable(&stock), 98);

    // An actor without the Activity permission neither receives nor activates.
    let before = stock.clone();
    assert_eq!(
        record_replacement_receipt(receipt([101]), false, 20, None, &carried, &mut stock),
        Err(StorageDamageError::Forbidden)
    );
    assert_eq!(stock, before);

    // Only one arrives fit; the other stays unreceived.
    let first =
        record_replacement_receipt(receipt([101]), true, 20, None, &carried, &mut stock).unwrap();
    assert_eq!(activate(true, &mut stock), released([101]));
    assert_eq!(exchangeable(&stock), 99);
    assert_eq!(stock[&id(102)].inspection_id, None);

    assert_eq!(
        record_replacement_receipt(receipt([101]), true, 30, Some(&first), &carried, &mut stock),
        Ok(first.clone())
    );
    // The repeat releases nothing, so it adds no second audit record.
    assert_eq!(activate(true, &mut stock), ReplacementRelease::default());
    // A repeat is refused once the permission is gone.
    assert_eq!(
        record_replacement_receipt(
            receipt([101]),
            false,
            30,
            Some(&first),
            &carried,
            &mut stock
        ),
        Err(StorageDamageError::Forbidden)
    );
    assert_eq!(
        record_replacement_receipt(receipt([102]), true, 30, Some(&first), &carried, &mut stock),
        Err(StorageDamageError::RetryConflict)
    );
    assert_eq!(exchangeable(&stock), 99);

    // A received replacement damaged later is a new storage damage case.
    let again = DamageReportRequest {
        id: id(213),
        ..damage([101])
    };
    record_damage(again, 40, None, &mut stock).unwrap();
    assert_eq!(exchangeable(&stock), 98);
}

#[test]
fn ineligible_replacements_are_not_received() {
    let mut base = stock(3);
    record_damage(damage([1, 2]), 10, None, &mut base).unwrap();
    base.insert(id(101), replacement(101, 1));
    let carried = manifest([101, 102]);

    for ineligible in [
        StockUnit {
            qc_passed: false,
            ..replacement(102, 2)
        },
        StockUnit {
            batch_revoked: true,
            ..replacement(102, 2)
        },
        StockUnit {
            status: StockStatus::Revoked,
            ..replacement(102, 2)
        },
        StockUnit {
            status: StockStatus::Exchanged,
            ..replacement(102, 2)
        },
        StockUnit {
            storage_replacement: None,
            ..replacement(102, 2)
        },
        StockUnit {
            inspection_id: Some(id(214)),
            ..replacement(102, 2)
        },
        StockUnit {
            order_id: id(999),
            ..replacement(102, 2)
        },
        // The original is not damaged, then unknown.
        replacement(102, 3),
        replacement(102, 999),
        // A second replacement for an original in the same receipt.
        replacement(102, 1),
    ] {
        let mut stock = base.clone();
        stock.insert(id(102), ineligible);
        let before = stock.clone();
        assert_eq!(
            record_replacement_receipt(receipt([101, 102]), true, 20, None, &carried, &mut stock),
            Err(StorageDamageError::IneligibleReceipt)
        );
        assert_eq!(stock, before);
    }

    // An otherwise eligible replacement of another allocation, another shipment,
    // an empty receipt and an unknown unit.
    let mut stock = base.clone();
    stock.insert(id(102), replacement(102, 2));
    let before = stock.clone();
    let mut other_shipment = carried.clone();
    other_shipment.shipment_id = id(999);
    for (request, from) in [
        (receipt([102]), manifest([101])),
        (receipt([101]), other_shipment),
        (receipt([]), carried.clone()),
        (receipt([555]), manifest([555])),
    ] {
        assert_eq!(
            record_replacement_receipt(request, true, 20, None, &from, &mut stock),
            Err(StorageDamageError::IneligibleReceipt)
        );
    }
    assert_eq!(stock, before);

    // A later receipt cannot add a second fit replacement for the same original.
    record_replacement_receipt(receipt([101]), true, 20, None, &carried, &mut stock).unwrap();
    stock.insert(id(103), replacement(103, 1));
    let later = ReplacementReceiptRequest {
        inspection_id: id(215),
        ..receipt([103])
    };
    assert_eq!(
        record_replacement_receipt(later, true, 30, None, &manifest([103]), &mut stock),
        Err(StorageDamageError::IneligibleReceipt)
    );
}

#[test]
fn follow_up_of_an_unfit_replacement_keeps_the_original_and_is_not_billed_again() {
    let mut stock = stock(2);
    let report = record_damage(damage([1, 2]), 10, None, &mut stock).unwrap();
    let reports = std::slice::from_ref(&report);
    let mut allocations = BTreeMap::new();
    record_replacement_charge(
        shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 }),
        id(208),
        15,
        None,
        reports,
        &mut allocations,
    )
    .unwrap();
    stock.insert(id(101), replacement(101, 1));
    stock.insert(id(102), replacement(102, 2));
    record_replacement_receipt(
        receipt([102]),
        true,
        20,
        None,
        &manifest([101, 102]),
        &mut stock,
    )
    .unwrap();

    // Approval of the follow-up revokes the unit that did not arrive fit.
    stock.get_mut(&id(101)).unwrap().status = StockStatus::Revoked;
    stock.insert(id(103), replacement(103, 1));
    let follow_up = ReplacementManifest {
        shipment_id: id(216),
        ..manifest([103])
    };
    let request = ReplacementReceiptRequest {
        inspection_id: id(217),
        shipment_id: id(216),
        ..receipt([103])
    };
    record_replacement_receipt(request, true, 30, None, &follow_up, &mut stock).unwrap();
    assert_eq!(activate(true, &mut stock), released([102, 103]));
    assert!(!stock[&id(101)].can_exchange());

    let mut billed_again = shipment(ReplacementShipping::Dedicated { actual_rp: 40_000 });
    billed_again.id = id(216);
    billed_again.unit_prices_rp.remove(&id(2));
    assert_eq!(
        record_replacement_charge(billed_again, id(208), 35, None, reports, &mut allocations),
        Err(StorageDamageError::IneligibleReplacement)
    );
}

#[test]
fn a_revoked_replacement_batch_is_held_without_blocking_the_release() {
    let mut stock = stock(2);
    for unit in stock.values_mut() {
        unit.status = StockStatus::Inactive;
    }
    record_damage(damage([1, 2]), 10, None, &mut stock).unwrap();
    stock.insert(id(101), replacement(101, 1));
    stock.insert(id(102), replacement(102, 2));
    record_replacement_receipt(
        receipt([101, 102]),
        true,
        20,
        None,
        &manifest([101, 102]),
        &mut stock,
    )
    .unwrap();

    // The batch of one replacement is revoked before the order is confirmed.
    stock.get_mut(&id(101)).unwrap().batch_revoked = true;
    let release = activate(true, &mut stock);
    assert_eq!(release.activation, released([102]).activation);
    assert_eq!(release.held_unit_ids, BTreeSet::from([id(101)]));
    assert!(stock[&id(102)].can_exchange());
    assert!(!stock[&id(101)].can_exchange());
    assert_eq!(stock[&id(101)].status, StockStatus::Inactive);

    // It stays listed until it is handled, with nothing left to release.
    let repeat = activate(true, &mut stock);
    assert_eq!(repeat.activation, None);
    assert_eq!(repeat.held_unit_ids, BTreeSet::from([id(101)]));

    // The revoked batch frees the original. Here the unit is marked revoked
    // before the follow-up arrives.
    stock.get_mut(&id(101)).unwrap().status = StockStatus::Revoked;
    assert_eq!(activate(true, &mut stock), ReplacementRelease::default());
    stock.insert(id(103), replacement(103, 1));
    let follow_up = ReplacementManifest {
        shipment_id: id(216),
        ..manifest([103])
    };
    let request = ReplacementReceiptRequest {
        inspection_id: id(217),
        shipment_id: id(216),
        ..receipt([103])
    };
    record_replacement_receipt(request, true, 30, None, &follow_up, &mut stock).unwrap();
    assert_eq!(activate(true, &mut stock), released([103]));
}
