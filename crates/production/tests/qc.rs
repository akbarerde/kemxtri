use std::time::SystemTime;

use kemxtri_production::qc::{
    Action, BatchQc, DestructionRecord, Error, Finding, Inspector, Recovery, Target, Unit,
};

const AT: SystemTime = SystemTime::UNIX_EPOCH;
const BATCH_ID: &str = "test-batch";
const PRINTER: &str = "test-operator";
const QC: Inspector<'_> = Inspector {
    actor: "test-inspector",
    can_qc: true,
};

fn batch() -> BatchQc {
    let mut lines = include_str!("fixtures/qc-manifest.csv").lines();
    assert_eq!(lines.next(), Some("row,sequence_number,qr_uid"));
    let units = lines
        .enumerate()
        .map(|(index, line)| {
            let [row, sequence, uid] = line.split(',').collect::<Vec<_>>()[..] else {
                panic!("invalid synthetic manifest row");
            };
            let expected_row = index + 1;
            assert_eq!(row, expected_row.to_string());
            assert_eq!(sequence, format!("{expected_row:04}"));
            Unit {
                id: format!("test-unit-{row}"),
                qr_uid: Some(uid.to_owned()),
            }
        })
        .collect();
    BatchQc::new(BATCH_ID, 1, units, PRINTER, AT).unwrap()
}

fn fail(batch: &mut BatchQc, row: u32) -> Target {
    let target = batch.target(row).unwrap();
    batch
        .inspect(
            QC,
            target.clone(),
            Finding::Failed {
                reason: "synthetic defect".into(),
            },
            AT,
        )
        .unwrap();
    target
}

fn disposal(target: &Target, id: &str) -> DestructionRecord {
    DestructionRecord {
        id: id.into(),
        batch_id: BATCH_ID.into(),
        unit_id: target.unit.id.clone(),
        attempt: target.attempt,
    }
}

fn reuse(destruction_record: DestructionRecord) -> Recovery {
    Recovery::Reuse { destruction_record }
}

fn replacement() -> Unit {
    Unit {
        id: "test-replacement".into(),
        qr_uid: Some("SYN0000000004".into()),
    }
}

fn replace(issued_unit: Unit) -> Recovery {
    Recovery::Replace {
        reason: "unit missing".into(),
        issued_unit,
    }
}

#[test]
fn only_an_independent_permitted_inspector_can_pass_the_batch() {
    let mut batch = batch();
    for row in 1..=3 {
        batch
            .inspect(QC, batch.target(row).unwrap(), Finding::Passed, AT)
            .unwrap();
    }
    for inspector in [
        Inspector {
            actor: PRINTER,
            can_qc: true,
        },
        Inspector {
            actor: "test-unauthorized",
            can_qc: false,
        },
    ] {
        assert_eq!(
            batch.pass_batch(inspector, batch.review_version(), AT),
            Err(Error::Forbidden)
        );
    }
    assert!(batch.passed_units().is_none());
    batch.pass_batch(QC, batch.review_version(), AT).unwrap();
    let passed = batch.passed_units().unwrap().count();
    assert_eq!(passed, 3);
    let audit = batch.audit();
    assert_eq!(audit[0].actor, PRINTER);
    assert_eq!(audit[0].action, Action::PrintStarted);
    assert_eq!(audit[4].actor, QC.actor);
    assert_eq!(audit[4].at, AT);
    assert_eq!(audit[4].manifest_version, 1);
    assert_eq!(
        audit[4].action,
        Action::BatchPassed {
            unit_count: 3,
            qc_revision: 4
        }
    );
}

#[test]
fn documented_destruction_allows_one_reprint_of_the_same_uid() {
    let mut batch = batch();
    let old = fail(&mut batch, 2);
    assert_eq!(
        batch.start_reprint(PRINTER, old.clone(), AT),
        Err(Error::WrongState)
    );
    assert_eq!(
        batch.approve_recovery(QC, old.clone(), reuse(disposal(&old, " ")), AT,),
        Err(Error::InvalidDestructionRecord),
    );
    assert_eq!(batch.audit().len(), 2);
    let destruction_record = disposal(&old, "test-disposal-1");
    let next = batch
        .approve_recovery(QC, old.clone(), reuse(destruction_record.clone()), AT)
        .unwrap();
    assert_eq!(
        next,
        Target {
            attempt: 2,
            ..old.clone()
        }
    );
    assert_eq!(
        batch.approve_recovery(QC, old.clone(), reuse(destruction_record.clone()), AT),
        Err(Error::StaleTarget),
    );
    assert_eq!(
        batch.audit()[2].action,
        Action::ReprintApproved {
            target: old,
            destruction_record
        },
    );
    assert_eq!(
        batch.inspect(QC, next.clone(), Finding::Passed, AT),
        Err(Error::WrongState),
    );
    batch.start_reprint(PRINTER, next.clone(), AT).unwrap();
    assert_eq!(
        batch.start_reprint(PRINTER, next.clone(), AT),
        Err(Error::WrongState)
    );
    assert_eq!(
        batch.pass_batch(QC, batch.review_version(), AT),
        Err(Error::WrongState)
    );
    batch.inspect(QC, next, Finding::Passed, AT).unwrap();
    assert_eq!(batch.audit().len(), 5);
}

#[test]
fn missing_unit_needs_official_replacement_and_keeps_the_order_quantity() {
    let mut batch = batch();
    let old = fail(&mut batch, 2);
    let duplicate_uid = Unit {
        id: "different-unit".into(),
        ..old.unit.clone()
    };
    assert_eq!(
        batch.approve_recovery(QC, old.clone(), replace(duplicate_uid), AT),
        Err(Error::DuplicateUnit),
    );
    let new_unit = replacement();
    let next = batch
        .approve_recovery(QC, old.clone(), replace(new_unit.clone()), AT)
        .unwrap();
    assert_eq!(next.row, old.row);
    assert_eq!(next.manifest_version, 2);
    assert_eq!(next.unit, new_unit);
    assert_eq!(
        batch.start_reprint(PRINTER, old.clone(), AT),
        Err(Error::StaleTarget)
    );
    assert!(batch.passed_units().is_none());
    let mut wrong_uid = next.clone();
    wrong_uid.unit.qr_uid = old.unit.qr_uid.clone();
    assert_eq!(
        batch.start_reprint(PRINTER, wrong_uid, AT),
        Err(Error::StaleTarget)
    );
    assert_eq!(
        batch.audit()[2].action,
        Action::ReplacementApproved {
            target: old.clone(),
            issued_unit: new_unit.clone(),
            reason: "unit missing".into()
        },
    );
    assert_eq!(batch.audit()[2].manifest_version, 2);
    batch
        .start_reprint("test-reprint-operator", next, AT)
        .unwrap();
    for row in 1..=3 {
        batch
            .inspect(QC, batch.target(row).unwrap(), Finding::Passed, AT)
            .unwrap();
    }
    assert_eq!(
        batch.pass_batch(
            Inspector {
                actor: "test-reprint-operator",
                can_qc: true
            },
            batch.review_version(),
            AT
        ),
        Err(Error::Forbidden),
    );
    batch.pass_batch(QC, batch.review_version(), AT).unwrap();
    let eligible: Vec<_> = batch.passed_units().unwrap().collect();
    assert_eq!(eligible.len(), 3);
    assert_eq!(eligible[1], &new_unit);
    assert!(!eligible.contains(&&old.unit));
}

#[test]
fn pending_and_failed_batches_do_not_offer_units() {
    let mut first = batch();
    let second_unit = Unit {
        id: "test-unit-4".into(),
        qr_uid: Some("SYN0000000005".into()),
    };
    let mut second = BatchQc::new("test-batch-2", 1, vec![second_unit], PRINTER, AT).unwrap();
    for row in 1..=3 {
        first
            .inspect(QC, first.target(row).unwrap(), Finding::Passed, AT)
            .unwrap();
    }
    first.pass_batch(QC, first.review_version(), AT).unwrap();
    fail(&mut second, 1);
    assert!(first.passed_units().is_some());
    assert!(second.passed_units().is_none());
    assert_eq!(
        second.pass_batch(QC, second.review_version(), AT),
        Err(Error::WrongState)
    );
    fail(&mut first, 1);
    assert!(first.passed_units().is_none());
}

#[test]
fn a_batch_without_qr_replaces_the_unit_without_issuing_a_uid() {
    let old = Unit {
        id: "test-no-qr-1".into(),
        qr_uid: None,
    };
    let mut batch = BatchQc::new(BATCH_ID, 1, vec![old], PRINTER, AT).unwrap();
    let failed = fail(&mut batch, 1);
    assert_eq!(
        batch.approve_recovery(QC, failed.clone(), replace(replacement()), AT),
        Err(Error::InvalidInput),
    );
    let new_unit = Unit {
        id: "test-no-qr-2".into(),
        qr_uid: None,
    };
    let next = batch
        .approve_recovery(QC, failed, replace(new_unit.clone()), AT)
        .unwrap();
    batch.start_reprint(PRINTER, next.clone(), AT).unwrap();
    batch.inspect(QC, next, Finding::Passed, AT).unwrap();
    batch.pass_batch(QC, batch.review_version(), AT).unwrap();
    assert_eq!(
        batch.passed_units().unwrap().collect::<Vec<_>>(),
        [&new_unit]
    );
}

#[test]
fn destruction_evidence_cannot_be_reused_for_a_second_failed_print() {
    let mut batch = batch();
    let old = fail(&mut batch, 2);
    let first_record = disposal(&old, "test-disposal-1");
    let next = batch
        .approve_recovery(QC, old, reuse(first_record.clone()), AT)
        .unwrap();
    batch.start_reprint(PRINTER, next, AT).unwrap();
    let second_failure = fail(&mut batch, 2);
    let fresh_record = disposal(&second_failure, "test-disposal-2");
    for invalid in [
        first_record.clone(),
        DestructionRecord {
            attempt: second_failure.attempt,
            ..first_record
        },
        DestructionRecord {
            batch_id: "test-other-batch".into(),
            ..fresh_record.clone()
        },
        DestructionRecord {
            unit_id: "test-other-unit".into(),
            ..fresh_record
        },
    ] {
        assert_eq!(
            batch.approve_recovery(QC, second_failure.clone(), reuse(invalid), AT),
            Err(Error::InvalidDestructionRecord)
        );
    }
    assert!(batch.passed_units().is_none());
    let new_unit = replacement();
    let approved = batch
        .approve_recovery(QC, second_failure, replace(new_unit.clone()), AT)
        .unwrap();
    assert_eq!(approved.unit, new_unit);
}

#[test]
fn an_inspector_cannot_become_a_reprint_operator_for_the_batch() {
    let mut batch = batch();
    let other_inspector = Inspector {
        actor: "test-second-inspector",
        can_qc: true,
    };
    batch
        .inspect(
            other_inspector,
            batch.target(1).unwrap(),
            Finding::Passed,
            AT,
        )
        .unwrap();
    let old = fail(&mut batch, 2);
    let evidence = disposal(&old, "test-disposal-1");
    let next = batch
        .approve_recovery(QC, old, reuse(evidence), AT)
        .unwrap();
    assert_eq!(
        batch.start_reprint(other_inspector.actor, next.clone(), AT),
        Err(Error::Forbidden)
    );
    assert_eq!(
        batch.inspect(QC, next.clone(), Finding::Passed, AT),
        Err(Error::WrongState)
    );
    batch.start_reprint(PRINTER, next, AT).unwrap();
}

#[test]
fn a_batch_pass_cannot_be_replayed_after_a_same_uid_reprint() {
    let mut batch = batch();
    for row in 1..=3 {
        batch
            .inspect(QC, batch.target(row).unwrap(), Finding::Passed, AT)
            .unwrap();
    }
    let reviewed = batch.review_version();
    batch.pass_batch(QC, reviewed.clone(), AT).unwrap();
    let old = fail(&mut batch, 2);
    let evidence = disposal(&old, "test-disposal-1");
    let next = batch
        .approve_recovery(QC, old, reuse(evidence), AT)
        .unwrap();
    batch.start_reprint(PRINTER, next.clone(), AT).unwrap();
    batch.inspect(QC, next, Finding::Passed, AT).unwrap();
    let new_review = batch.review_version();
    assert_eq!(new_review.manifest_version, reviewed.manifest_version);
    assert_eq!(batch.pass_batch(QC, reviewed, AT), Err(Error::StaleReview));
    assert!(batch.passed_units().is_none());
    batch.pass_batch(QC, new_review, AT).unwrap();
    assert_eq!(batch.passed_units().unwrap().count(), 3);
}
