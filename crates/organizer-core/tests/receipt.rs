use std::collections::{BTreeMap, BTreeSet};

use kemxtri_organizer_core::receipt::*;

const ITEM: &str = "item-1";
const RECEIVER: &str = "fixture-receiver";
const NOW_MS: i64 = 1_800_000_000_000;

fn scope(organizer_id: &str) -> ReceiptScope {
    ReceiptScope {
        organizer_id: organizer_id.into(),
        activity_id: "activity-1".into(),
        order_id: "order-1".into(),
    }
}

fn manifest(scope: ReceiptScope, first: u32, quantity: u32) -> ShipmentManifest {
    ShipmentManifest {
        scope,
        shipment_id: format!("shipment-{first}"),
        allocation_version: 1,
        waybill: format!("fixture-waybill-{first}"),
        items: BTreeMap::from([(
            ITEM.into(),
            ManifestItem {
                planned_quantity: quantity,
                qr_uids: Some((first..first + quantity).map(uid).collect()),
            },
        )]),
    }
}

fn uid(value: u32) -> String {
    format!("TEST{value:010}")
}

fn received(manifest: &ShipmentManifest, quantity: u32) -> InspectionSubmission {
    InspectionSubmission {
        operation_id: "operation-1".into(),
        allocation_version: manifest.allocation_version,
        expected_revision: 0,
        waybill: manifest.waybill.clone(),
        items: BTreeMap::from([(
            ITEM.into(),
            ItemInspection {
                received_quantity: quantity,
                fit_quantity: quantity,
                damage_by_kind: BTreeMap::new(),
                qr_evidence: None,
            },
        )]),
    }
}

fn access<'a>(scope: &'a ReceiptScope, photos: &'a BTreeSet<String>) -> ReceiptAccess<'a> {
    ReceiptAccess {
        scope,
        actor_id: RECEIVER,
        designated_receiver_id: RECEIVER,
        can_inspect: true,
        verified_photo_refs: photos,
    }
}

fn record(decision: InspectionDecision<'_>) -> InspectionRecord {
    match decision {
        InspectionDecision::Record(record) => *record,
        InspectionDecision::Replay(_) => panic!("expected a new inspection record"),
    }
}

#[test]
fn uat_036_accounts_for_each_damage_kind_and_requires_its_photo() {
    let shipment = manifest(scope("organizer-a"), 1, 600);
    let photos = BTreeSet::from(["fixture-photo-tear".into(), "fixture-photo-clasp".into()]);
    let access = access(&shipment.scope, &photos);
    let mut submission = received(&shipment, 600);
    let inspection = submission.items.get_mut(ITEM).unwrap();
    inspection.fit_quantity = 580;
    inspection.damage_by_kind = BTreeMap::from([
        (
            "tear".into(),
            Damage {
                quantity: 12,
                photo_refs: BTreeSet::from(["fixture-photo-tear".into()]),
            },
        ),
        (
            "clasp".into(),
            Damage {
                quantity: 8,
                photo_refs: BTreeSet::new(),
            },
        ),
    ]);
    assert_eq!(
        confirm_inspection(&access, &shipment, submission.clone(), &[], NOW_MS).unwrap_err(),
        InspectionError::InvalidCounts(ITEM.into())
    );
    let damage = submission
        .items
        .get_mut(ITEM)
        .unwrap()
        .damage_by_kind
        .get_mut("clasp")
        .unwrap();
    damage.photo_refs.insert("fixture-photo-clasp".into());
    let stored = record(confirm_inspection(&access, &shipment, submission, &[], NOW_MS).unwrap());
    assert_eq!(stored.receiver_id, RECEIVER);
    assert_eq!(stored.recorded_at_ms, NOW_MS);
    assert_eq!(stored.submission.items[ITEM].received_quantity, 600);
    assert_eq!(stored.submission.items[ITEM].fit_quantity, 580);
    assert_eq!(stored.results[ITEM].shortage_quantity, 0);
    assert_eq!(stored.results[ITEM].damaged_quantity, 20);
    assert_eq!(
        stored.submission.items[ITEM].damage_by_kind["tear"].quantity,
        12
    );
    assert_eq!(
        stored.submission.items[ITEM].damage_by_kind["clasp"].quantity,
        8
    );
}

#[test]
fn one_damaged_unit_can_have_more_than_one_damage_kind() {
    let shipment = manifest(scope("organizer-a"), 1, 2);
    let photos = BTreeSet::from(["fixture-photo-tear".into(), "fixture-photo-clasp".into()]);
    let access = access(&shipment.scope, &photos);
    let mut submission = received(&shipment, 2);
    let inspection = submission.items.get_mut(ITEM).unwrap();
    inspection.fit_quantity = 1;
    inspection.damage_by_kind = BTreeMap::from([
        (
            "tear".into(),
            Damage {
                quantity: 1,
                photo_refs: BTreeSet::from(["fixture-photo-tear".into()]),
            },
        ),
        (
            "clasp".into(),
            Damage {
                quantity: 1,
                photo_refs: BTreeSet::from(["fixture-photo-clasp".into()]),
            },
        ),
    ]);
    let stored =
        record(confirm_inspection(&access, &shipment, submission.clone(), &[], NOW_MS).unwrap());
    assert_eq!(stored.results[ITEM].damaged_quantity, 1);
    assert_eq!(stored.submission.items[ITEM].damage_by_kind.len(), 2);

    let damage = submission
        .items
        .get_mut(ITEM)
        .unwrap()
        .damage_by_kind
        .get_mut("tear")
        .unwrap();
    damage.quantity = 2;
    assert_eq!(
        confirm_inspection(&access, &shipment, submission, &[], NOW_MS).unwrap_err(),
        InspectionError::InvalidCounts(ITEM.into())
    );
}

#[test]
fn uat_040_counts_shortage_against_the_first_waybill_only() {
    let scope = scope("organizer-a");
    let mut first = manifest(scope.clone(), 1, 600);
    let mut next = manifest(scope.clone(), 601, 400);
    first.items.get_mut(ITEM).unwrap().qr_uids = None;
    next.items.get_mut(ITEM).unwrap().qr_uids = None;
    let mut submission = received(&first, 580);
    let photos = BTreeSet::new();
    let access = access(&scope, &photos);
    submission.waybill = next.waybill.clone();
    assert_eq!(
        confirm_inspection(&access, &first, submission, &[], NOW_MS).unwrap_err(),
        InspectionError::ShipmentMismatch
    );
    let stored =
        record(confirm_inspection(&access, &first, received(&first, 580), &[], NOW_MS).unwrap());
    let counts = &stored.results[ITEM];
    assert_eq!(counts.planned_quantity, 600);
    assert_eq!(counts.shortage_quantity, 20);
    assert_eq!(counts.damaged_quantity, 0);
    assert_eq!(
        counts.shortage_quantity + next.items[ITEM].planned_quantity,
        420
    );
    assert_eq!(stored.submission.waybill, first.waybill);
}

#[test]
fn uat_042_deduplicates_scans_and_keeps_candidates_unmatched() {
    let shipment = manifest(scope("organizer-a"), 1, 600);
    let photos = BTreeSet::new();
    let access = access(&shipment.scope, &photos);
    let mut submission = received(&shipment, 580);
    assert_eq!(
        confirm_inspection(&access, &shipment, submission.clone(), &[], NOW_MS).unwrap_err(),
        InspectionError::InvalidQrEvidence(ITEM.into())
    );
    submission.items.get_mut(ITEM).unwrap().qr_evidence = Some(QrEvidence::Scans {
        unique_uids: (1..=580).chain([580]).map(uid).collect(),
        unreadable_quantity: 0,
    });
    let stored = record(confirm_inspection(&access, &shipment, submission, &[], NOW_MS).unwrap());
    let qr = stored.results[ITEM].qr_reconciliation.as_ref().unwrap();
    assert_eq!(qr.matched_quantity, 580);
    assert_eq!(qr.unmatched_uids, (581..=600).map(uid).collect());
    assert!(qr.unexpected_uids.is_empty());
}

#[test]
fn uat_043_retains_received_count_for_unreadable_and_foreign_qr() {
    let shipment = manifest(scope("organizer-a"), 1, 600);
    let photos = BTreeSet::new();
    let access = access(&shipment.scope, &photos);
    let next = manifest(shipment.scope.clone(), 601, 400);
    let other_uid = next.items[ITEM].qr_uids.as_ref().unwrap().first().unwrap();
    for (foreign, unreadable) in [
        (BTreeSet::new(), 1),
        (BTreeSet::from([other_uid.clone()]), 0),
    ] {
        let mut submission = received(&shipment, 580);
        let mut unique_uids: BTreeSet<_> = (1..=579).map(uid).collect();
        unique_uids.extend(foreign.iter().cloned());
        submission.items.get_mut(ITEM).unwrap().qr_evidence = Some(QrEvidence::Scans {
            unique_uids,
            unreadable_quantity: unreadable,
        });
        let stored =
            record(confirm_inspection(&access, &shipment, submission, &[], NOW_MS).unwrap());
        let qr = stored.results[ITEM].qr_reconciliation.as_ref().unwrap();
        assert_eq!(stored.submission.items[ITEM].received_quantity, 580);
        assert_eq!(stored.results[ITEM].shortage_quantity, 20);
        assert_eq!(qr.matched_quantity, 579);
        assert_eq!(qr.unmatched_uids.len(), 21);
        assert_eq!(qr.unexpected_uids, foreign);
        assert_eq!(qr.unreadable_quantity, unreadable);
    }
}

#[test]
fn inspections_are_idempotent_and_corrections_keep_the_original_audit() {
    let mut shipment = manifest(scope("organizer-a"), 1, 4);
    let photos = BTreeSet::new();
    let scope = shipment.scope.clone();
    let access = access(&scope, &photos);
    let mut original = received(&shipment, 3);
    original.items.get_mut(ITEM).unwrap().qr_evidence =
        Some(QrEvidence::ReportedMissing(BTreeSet::from([uid(4)])));
    let mut history = vec![record(
        confirm_inspection(&access, &shipment, original.clone(), &[], NOW_MS).unwrap(),
    )];

    let mut correction = received(&shipment, 4);
    assert_eq!(
        confirm_inspection(&access, &shipment, correction.clone(), &history, NOW_MS).unwrap_err(),
        InspectionError::OperationConflict
    );
    correction.operation_id = "operation-2".into();
    assert_eq!(
        confirm_inspection(&access, &shipment, correction.clone(), &history, NOW_MS).unwrap_err(),
        InspectionError::StaleInspection
    );
    correction.expected_revision = 1;
    shipment.allocation_version = 2;
    assert_eq!(
        confirm_inspection(&access, &shipment, correction.clone(), &history, NOW_MS).unwrap_err(),
        InspectionError::StaleInspection
    );
    correction.allocation_version = 2;
    history.push(record(
        confirm_inspection(&access, &shipment, correction.clone(), &history, NOW_MS + 1).unwrap(),
    ));
    assert_eq!(history[1].revision, 2);
    assert_eq!(history[1].results[ITEM].shortage_quantity, 0);
    let InspectionDecision::Replay(replay) =
        confirm_inspection(&access, &shipment, original, &history, NOW_MS + 2).unwrap()
    else {
        panic!("expected replay of original inspection")
    };
    assert_eq!(replay, &history[0]);
    assert_eq!(replay.results[ITEM].shortage_quantity, 1);
    assert_eq!(replay.recorded_at_ms, NOW_MS);
}

#[test]
fn same_order_shipment_actor_and_operation_ids_are_isolated_by_organizer() {
    let a = manifest(scope("organizer-a"), 1, 4);
    let b = manifest(scope("organizer-b"), 1, 4);
    let a_photos = BTreeSet::from(["fixture-photo-a".into()]);
    let b_photos = BTreeSet::from(["fixture-photo-b".into()]);
    let mut actor_a = access(&a.scope, &a_photos);
    let actor_b = access(&b.scope, &b_photos);
    let mut submission = received(&a, 4);
    let inspection = submission.items.get_mut(ITEM).unwrap();
    inspection.fit_quantity = 3;
    inspection.damage_by_kind.insert(
        "tear".into(),
        Damage {
            quantity: 1,
            photo_refs: a_photos.clone(),
        },
    );
    let history = [record(
        confirm_inspection(&actor_a, &a, submission.clone(), &[], NOW_MS).unwrap(),
    )];
    assert_eq!(
        confirm_inspection(&actor_b, &a, submission.clone(), &history, NOW_MS).unwrap_err(),
        InspectionError::Forbidden
    );
    assert_eq!(
        confirm_inspection(&actor_b, &b, submission.clone(), &history, NOW_MS).unwrap_err(),
        InspectionError::InvalidCounts(ITEM.into())
    );
    let mut valid_b = submission.clone();
    valid_b
        .items
        .get_mut(ITEM)
        .unwrap()
        .damage_by_kind
        .get_mut("tear")
        .unwrap()
        .photo_refs = b_photos.clone();
    let own = record(confirm_inspection(&actor_b, &b, valid_b, &history, NOW_MS + 1).unwrap());
    assert_eq!(own.scope, b.scope);
    assert_eq!(own.revision, 1);
    actor_a.can_inspect = false;
    assert_eq!(
        confirm_inspection(&actor_a, &a, submission.clone(), &history, NOW_MS).unwrap_err(),
        InspectionError::Forbidden
    );
    actor_a.can_inspect = true;
    actor_a.designated_receiver_id = "replacement-receiver";
    assert_eq!(
        confirm_inspection(&actor_a, &a, submission, &history, NOW_MS).unwrap_err(),
        InspectionError::Forbidden
    );
}

#[test]
fn multi_item_inspection_matches_each_items_own_allocation() {
    let mut shipment = manifest(scope("organizer-a"), 1, 2);
    shipment.items.insert(
        "item-2".into(),
        ManifestItem {
            planned_quantity: 1,
            qr_uids: Some(BTreeSet::from([uid(3)])),
        },
    );
    let photos = BTreeSet::new();
    let access = access(&shipment.scope, &photos);
    let mut submission = received(&shipment, 1);
    assert_eq!(
        confirm_inspection(&access, &shipment, submission.clone(), &[], NOW_MS).unwrap_err(),
        InspectionError::ShipmentMismatch
    );
    submission.items.get_mut(ITEM).unwrap().qr_evidence = Some(QrEvidence::Scans {
        unique_uids: BTreeSet::from([uid(3)]),
        unreadable_quantity: 0,
    });
    submission.items.insert(
        "item-2".into(),
        ItemInspection {
            received_quantity: 1,
            fit_quantity: 1,
            damage_by_kind: BTreeMap::new(),
            qr_evidence: None,
        },
    );
    assert_eq!(
        confirm_inspection(&access, &shipment, submission.clone(), &[], NOW_MS).unwrap_err(),
        InspectionError::InvalidQrEvidence("item-2".into())
    );
    submission.items.get_mut("item-2").unwrap().qr_evidence = Some(QrEvidence::Scans {
        unique_uids: BTreeSet::from([uid(1)]),
        unreadable_quantity: 0,
    });
    let stored =
        record(confirm_inspection(&access, &shipment, submission.clone(), &[], NOW_MS).unwrap());
    assert!(stored.cross_item_uid_conflicts.is_empty());
    for id in [ITEM, "item-2"] {
        let qr = stored.results[id].qr_reconciliation.as_ref().unwrap();
        assert_eq!(qr.matched_quantity, 0);
        assert_eq!(qr.unexpected_uids.len(), 1);
    }

    submission.items.get_mut(ITEM).unwrap().qr_evidence = Some(QrEvidence::Scans {
        unique_uids: BTreeSet::from([uid(1)]),
        unreadable_quantity: 0,
    });
    let stored = record(confirm_inspection(&access, &shipment, submission, &[], NOW_MS).unwrap());
    assert_eq!(stored.cross_item_uid_conflicts, BTreeSet::from([uid(1)]));
    assert_eq!(stored.results[ITEM].shortage_quantity, 1);
    assert_eq!(stored.results["item-2"].shortage_quantity, 0);
    for id in [ITEM, "item-2"] {
        let qr = stored.results[id].qr_reconciliation.as_ref().unwrap();
        assert_eq!(qr.matched_quantity, 0);
        assert!(qr.unexpected_uids.is_empty());
    }
    assert!(
        stored.results[ITEM]
            .qr_reconciliation
            .as_ref()
            .unwrap()
            .unmatched_uids
            .contains(&uid(1))
    );
}
