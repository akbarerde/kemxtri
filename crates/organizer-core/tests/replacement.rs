use std::collections::{BTreeMap, BTreeSet};

use kemxtri_organizer_core::replacement::{
    Approval, ApprovalAccess, ApprovalDecision, ApprovalError, ApprovalRequest, Coverage,
    CoverageStatus, Discrepancy, DiscrepancyScope, Disposition, DispositionRecord,
    InspectionStatus, IssuedUnit, KemxtriCosts, OriginRow, approve, received_fit_count,
    record_disposition, uncovered_units,
};

fn report(has_qr: bool, statuses: impl IntoIterator<Item = InspectionStatus>) -> Discrepancy {
    Discrepancy {
        scope: DiscrepancyScope {
            organizer_id: "organizer-a".into(),
            activity_id: "activity-a".into(),
            order_id: "order-a".into(),
            shipment_id: "shipment-a".into(),
            item_id: "item-a".into(),
        },
        report_id: "report-a".into(),
        revision: 1,
        complete: true,
        receipt_confirmed: false,
        has_qr,
        rows: (1..)
            .zip(statuses)
            .map(|(row, status)| {
                (
                    format!("old-{row:02}"),
                    OriginRow {
                        manifest_id: "manifest-a-v1".into(),
                        row,
                        uid: has_qr.then(|| format!("uid-old-{row:02}")),
                        status,
                    },
                )
            })
            .collect(),
    }
}

fn access(report: &Discrepancy) -> ApprovalAccess<'_> {
    ApprovalAccess {
        scope: &report.scope,
        actor_id: "fulfillment-a",
        can_approve: true,
    }
}

fn request(
    report: &Discrepancy,
    operation_id: &str,
    units: impl IntoIterator<Item = (String, Option<Disposition>)>,
) -> ApprovalRequest {
    ApprovalRequest {
        operation_id: operation_id.into(),
        report_id: report.report_id.clone(),
        report_revision: report.revision,
        units: units.into_iter().collect(),
        costs: KemxtriCosts {
            wristbands_idr: 40_000,
            shipping_idr: 15_000,
        },
    }
}

fn issue(id: &str, origin: &OriginRow) -> IssuedUnit {
    IssuedUnit {
        unit_id: format!("replacement-for-{id}"),
        uid: origin
            .uid
            .as_ref()
            .map(|uid| format!("replacement-for-{uid}")),
    }
}

fn approve_fixture<'a>(
    report: &Discrepancy,
    request: ApprovalRequest,
    coverage: &[Coverage],
    history: &'a [Approval],
) -> Result<ApprovalDecision<'a>, ApprovalError> {
    approve(
        &access(report),
        report,
        request,
        coverage,
        history,
        100,
        |id, origin| Ok(issue(id, origin)),
    )
}

fn recorded(result: Result<ApprovalDecision<'_>, ApprovalError>) -> Approval {
    let ApprovalDecision::Record(approval) = result.unwrap() else {
        panic!("approval should be new")
    };
    *approval
}

#[test]
fn damaged_units_get_disposition_instructions_and_execution_audit() {
    let report = report(false, [InspectionStatus::Damaged; 20]);
    let units = report.rows.keys().enumerate().map(|(index, id)| {
        let instruction = if index == 0 {
            Disposition::Return
        } else {
            Disposition::Destroy
        };
        (id.clone(), Some(instruction))
    });
    let approval = recorded(approve_fixture(
        &report,
        request(&report, "approve-a", units),
        &[],
        &[],
    ));
    assert_eq!(approval.replacements.len(), 20);
    assert_eq!(approval.revoked_uids().count(), 0);
    let mut returned = 0;
    let mut destroyed = 0;
    for (id, instruction) in &approval.request.units {
        let execution = DispositionRecord {
            action: instruction.unwrap(),
            performed_by: "receiver-a".into(),
            performed_at_ms: 125,
        };
        let first = record_disposition(&approval, id, execution.clone(), None).unwrap();
        assert_eq!(first, execution);
        let replay = DispositionRecord {
            performed_at_ms: 130,
            ..execution
        };
        assert_eq!(
            record_disposition(&approval, id, replay, Some(&first)),
            Ok(first.clone())
        );
        match first.action {
            Disposition::Return => returned += 1,
            Disposition::Destroy => destroyed += 1,
        }
    }
    assert_eq!((returned, destroyed), (1, 19));
    assert_eq!(received_fit_count(&approval, &BTreeMap::new(), &[]), 0);
    let inspections = approval
        .replacements
        .iter()
        .map(|unit| (unit.issued.unit_id.clone(), InspectionStatus::Fit))
        .collect();
    assert_eq!(received_fit_count(&approval, &inspections, &[]), 20);
}

#[test]
fn replaces_known_damaged_qr_units_once_with_new_ids_and_uids() {
    let mut report = report(true, [InspectionStatus::Damaged; 2]);
    let request = request(
        &report,
        "approve-qr",
        [
            ("old-01".into(), Some(Disposition::Return)),
            ("old-02".into(), Some(Disposition::Destroy)),
        ],
    );
    let history = [recorded(approve_fixture(
        &report,
        request.clone(),
        &[],
        &[],
    ))];
    let approval = &history[0];
    assert_eq!(
        approval.revoked_uids().collect::<BTreeSet<_>>(),
        BTreeSet::from(["uid-old-01", "uid-old-02"])
    );
    for unit in &approval.replacements {
        assert_eq!(unit.origin, report.rows[&unit.origin_unit_id]);
        assert_ne!(unit.origin_unit_id, unit.issued.unit_id);
        assert_ne!(unit.origin.uid, unit.issued.uid);
    }
    assert_eq!(
        (&*approval.approved_by, approval.approved_at_ms),
        ("fulfillment-a", 100)
    );
    assert_eq!(approval.request.report_id, report.report_id);
    assert_eq!(approval.scope, report.scope);
    assert_eq!(
        approval.request.costs,
        KemxtriCosts {
            wristbands_idr: 40_000,
            shipping_idr: 15_000
        }
    );
    assert_eq!(approval.organizer_charge_idr(), 0);

    report.revision += 1;
    report.receipt_confirmed = true;
    let replay: Result<_, ApprovalError> = approve(
        &access(&report),
        &report,
        request.clone(),
        &[],
        &history,
        200,
        |_, _| panic!("retry tried to issue another replacement"),
    );
    assert_eq!(replay, Ok(ApprovalDecision::Replay(approval)));
    let changed = ApprovalRequest {
        costs: KemxtriCosts {
            shipping_idr: 20_000,
            ..request.costs
        },
        ..request
    };
    assert_eq!(
        approve_fixture(&report, changed, &[], &history),
        Err(ApprovalError::OperationConflict)
    );
}

#[test]
fn deducts_same_discrepancy_coverage_by_unit_and_keeps_planned_balance_separate() {
    let mut report = report(false, [InspectionStatus::Missing; 20]);
    let mut coverage: Vec<_> = (1..=8)
        .map(|row| Coverage {
            origin_scope: report.scope.clone(),
            origin_unit_id: format!("old-{row:02}"),
            status: if row <= 4 {
                CoverageStatus::Scheduled
            } else {
                CoverageStatus::InTransit
            },
        })
        .collect();
    coverage.push(Coverage {
        status: CoverageStatus::InTransit,
        origin_scope: report.scope.clone(),
        origin_unit_id: "old-01".into(),
    });
    coverage.push(Coverage {
        status: CoverageStatus::Inactive,
        origin_scope: report.scope.clone(),
        origin_unit_id: "old-09".into(),
    });
    coverage.push(Coverage {
        status: CoverageStatus::Scheduled,
        origin_scope: DiscrepancyScope {
            shipment_id: "planned-balance-400".into(),
            ..report.scope.clone()
        },
        origin_unit_id: "old-10".into(),
    });
    coverage.push(Coverage {
        status: CoverageStatus::Scheduled,
        origin_scope: DiscrepancyScope {
            organizer_id: "other-organizer".into(),
            ..report.scope.clone()
        },
        origin_unit_id: "old-11".into(),
    });

    let units: BTreeMap<_, _> = uncovered_units(&report, &coverage, &[])
        .map(|(id, _)| (id.clone(), None))
        .collect();
    assert_eq!(units.len(), 12);
    assert!(units.contains_key("old-09"));
    let request = request(&report, "approve-12", units);
    let history = [recorded(approve_fixture(
        &report,
        request.clone(),
        &coverage,
        &[],
    ))];
    assert_eq!(history[0].replacements.len(), 12);
    assert_eq!(
        approve_fixture(&report, request.clone(), &coverage, &history),
        Ok(ApprovalDecision::Replay(&history[0]))
    );
    let duplicate = ApprovalRequest {
        operation_id: "another-operation".into(),
        ..request
    };
    assert_eq!(
        approve_fixture(&report, duplicate.clone(), &coverage, &history),
        Err(ApprovalError::InvalidSelection)
    );
    assert_eq!(uncovered_units(&report, &coverage, &history).count(), 0);

    report.report_id = "duplicate-report".into();
    assert_eq!(uncovered_units(&report, &coverage, &history).count(), 0);
    let already_in_transit = ApprovalRequest {
        report_id: report.report_id.clone(),
        units: BTreeMap::from([("old-08".into(), None)]),
        ..duplicate
    };
    assert_eq!(
        approve_fixture(&report, already_in_transit, &coverage, &history),
        Err(ApprovalError::InvalidSelection)
    );
}

#[test]
fn approval_is_bound_to_the_reviewed_report_even_when_revisions_match() {
    let mut report = report(true, [InspectionStatus::Missing]);
    let request = request(&report, "approve-a", [("old-01".into(), None)]);
    let first = recorded(approve_fixture(&report, request.clone(), &[], &[]));
    report.report_id = "another-report-at-revision-1".into();
    let never_issue = |_: &str, _: &OriginRow| -> Result<IssuedUnit, ApprovalError> {
        panic!("a different report must fail before issuance")
    };
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request.clone(),
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::ReportNotReady)
    );
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request,
            &[],
            &[first],
            200,
            never_issue
        ),
        Err(ApprovalError::OperationConflict)
    );
}

#[test]
fn only_current_fit_allocated_replacements_count_and_old_uid_stays_superseded() {
    let mut original = report(true, [InspectionStatus::Missing]);
    let first_request = request(&original, "first-approval", [("old-01".into(), None)]);
    let first = recorded(approve_fixture(&original, first_request.clone(), &[], &[]));
    let issued = &first.replacements[0].issued;
    original.rows.get_mut("old-01").unwrap().status = InspectionStatus::Fit;
    let history = [first.clone()];
    assert_eq!(
        approve_fixture(&original, first_request, &[], &history),
        Ok(ApprovalDecision::Replay(&first))
    );
    assert_eq!(first.revoked_uids().collect::<Vec<_>>(), vec!["uid-old-01"]);

    let mut inspections = BTreeMap::from([("old-01".into(), InspectionStatus::Fit)]);
    for status in [
        InspectionStatus::Damaged,
        InspectionStatus::Missing,
        InspectionStatus::Excess,
        InspectionStatus::Unresolved,
    ] {
        inspections.insert(issued.unit_id.clone(), status);
        assert_eq!(received_fit_count(&first, &inspections, &history), 0);
    }
    inspections.insert(issued.unit_id.clone(), InspectionStatus::Fit);
    assert_eq!(received_fit_count(&first, &inspections, &history), 1);

    let mut follow_up = report(true, []);
    follow_up.scope.shipment_id = "follow-up-shipment".into();
    follow_up.report_id = "follow-up-report".into();
    follow_up.rows.insert(
        issued.unit_id.clone(),
        OriginRow {
            manifest_id: "follow-up-manifest-v1".into(),
            row: 1,
            uid: issued.uid.clone(),
            status: InspectionStatus::Damaged,
        },
    );
    let second = recorded(approve_fixture(
        &follow_up,
        request(
            &follow_up,
            "second-approval",
            [(issued.unit_id.clone(), Some(Disposition::Destroy))],
        ),
        &[],
        &history,
    ));
    assert_eq!(
        second.revoked_uids().collect::<Vec<_>>(),
        issued.uid.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert_eq!(
        received_fit_count(&first, &inspections, &[first.clone(), second.clone()]),
        0
    );
    assert_eq!(received_fit_count(&second, &inspections, &[]), 0);
}

#[test]
fn blocks_unresolved_excess_stale_and_unauthorized_approvals_before_issuance() {
    let mut report = report(
        true,
        [
            InspectionStatus::Unresolved,
            InspectionStatus::Excess,
            InspectionStatus::Damaged,
        ],
    );
    let request = request(
        &report,
        "approve-a",
        [("old-03".into(), Some(Disposition::Return))],
    );
    let never_issue = |_: &str, _: &OriginRow| -> Result<IssuedUnit, ApprovalError> {
        panic!("invalid request tried to issue")
    };
    for id in ["old-01", "old-02"] {
        let wrong_unit = ApprovalRequest {
            units: BTreeMap::from([(id.into(), None)]),
            ..request.clone()
        };
        assert_eq!(
            approve(
                &access(&report),
                &report,
                wrong_unit,
                &[],
                &[],
                100,
                never_issue
            ),
            Err(ApprovalError::InvalidSelection)
        );
    }
    let no_instruction = ApprovalRequest {
        units: BTreeMap::from([("old-03".into(), None)]),
        ..request.clone()
    };
    assert_eq!(
        approve(
            &access(&report),
            &report,
            no_instruction,
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::InvalidDisposition)
    );
    let other_scope = DiscrepancyScope {
        organizer_id: "organizer-b".into(),
        ..report.scope.clone()
    };
    let unauthorized = ApprovalAccess {
        scope: &other_scope,
        ..access(&report)
    };
    assert_eq!(
        approve(
            &unauthorized,
            &report,
            request.clone(),
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::Forbidden)
    );
    let no_permission = ApprovalAccess {
        can_approve: false,
        ..access(&report)
    };
    assert_eq!(
        approve(
            &no_permission,
            &report,
            request.clone(),
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::Forbidden)
    );
    report.complete = false;
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request.clone(),
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::ReportNotReady)
    );
    report.complete = true;
    report.receipt_confirmed = true;
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request.clone(),
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::ReceiptConfirmed)
    );
    report.receipt_confirmed = false;
    report.revision = 2;
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request,
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::ReportNotReady)
    );
}

#[test]
fn rejects_missing_origin_uid_and_issuance_collisions() {
    let mut report = report(true, [InspectionStatus::Missing; 2]);
    let request = request(
        &report,
        "approve-a",
        report.rows.keys().cloned().map(|id| (id, None)),
    );
    for uid in [None, Some("uid-old-02"), Some("duplicate-new")] {
        let result: Result<_, ApprovalError> = approve(
            &access(&report),
            &report,
            request.clone(),
            &[],
            &[],
            100,
            |id, origin| {
                Ok(IssuedUnit {
                    uid: uid.map(str::to_owned),
                    ..issue(id, origin)
                })
            },
        );
        assert_eq!(result, Err(ApprovalError::InvalidReplacement));
    }
    report.rows.get_mut("old-02").unwrap().uid = None;
    let result: Result<_, ApprovalError> =
        approve(&access(&report), &report, request, &[], &[], 100, |_, _| {
            panic!("an unreconciled QR origin must fail before issuance")
        });
    assert_eq!(result, Err(ApprovalError::InvalidOrigin));
}

#[test]
fn rejects_origin_collisions_with_an_unselected_fit_row() {
    let mut report = report(true, [InspectionStatus::Missing, InspectionStatus::Fit]);
    let request = request(&report, "approve-a", [("old-01".into(), None)]);
    let fit = report.rows["old-02"].clone();
    let origin = report.rows.get_mut("old-01").unwrap();
    let original_uid = std::mem::replace(&mut origin.uid, fit.uid);
    let never_issue = |_: &str, _: &OriginRow| -> Result<IssuedUnit, ApprovalError> {
        panic!("an ambiguous origin must fail before issuance")
    };
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request.clone(),
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::InvalidOrigin)
    );

    let origin = report.rows.get_mut("old-01").unwrap();
    origin.uid = original_uid;
    origin.row = fit.row;
    assert_eq!(
        approve(
            &access(&report),
            &report,
            request,
            &[],
            &[],
            100,
            never_issue
        ),
        Err(ApprovalError::InvalidOrigin)
    );
}
