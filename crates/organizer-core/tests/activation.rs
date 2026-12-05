use std::collections::{BTreeMap, BTreeSet};

use kemxtri_organizer_core::activation::{
    ActivationError, Batch, BatchState, CODE_LIFETIME_MS, Challenge, ChallengeState, Confirmation,
    ConfirmationDecision, ConfirmationRequest, Credential, Item, Operation, Order, PhysicalState,
    RESEND_COOLDOWN_MS, ReceiptReview, ReceiverAccess, ReceiverAssignment, Scope, Unit,
    check_assignment, check_issue, check_new_code, check_review, confirm, ready_for_exchange,
};

const START: i64 = 1_000_000;
const SYNTHETIC_CODE: &str = "004201";
const REISSUED_CODE: &str = "003172";
const REASSIGNED_CODE: &str = "008305";

struct Fixture {
    scope: Scope,
    receipt_revision: u64,
    items: BTreeMap<String, Item>,
    batches: BTreeMap<String, Batch>,
    units: Vec<Unit>,
}

impl Fixture {
    fn split_order() -> Self {
        let units = (1..=1000)
            .map(|row| Unit {
                id: format!("fixture-unit-{row}"),
                batch_id: if row <= 600 { "batch-a" } else { "batch-b" }.into(),
                physical: if row <= 600 {
                    PhysicalState::ReceivedFit
                } else {
                    PhysicalState::AwaitingFitReceipt
                },
                credential: Credential::Inactive,
                storage_replacement: false,
            })
            .collect();
        Self {
            scope: Scope {
                organizer_id: "fixture-organizer".into(),
                activity_id: "fixture-activity".into(),
                order_id: "fixture-order".into(),
            },
            receipt_revision: 1,
            items: BTreeMap::from([(
                "printed".into(),
                Item {
                    quantity: 1000,
                    cancelled: false,
                    requires_qr: true,
                },
            )]),
            batches: ["batch-a", "batch-b"]
                .into_iter()
                .map(|id| {
                    (
                        id.into(),
                        Batch {
                            item_id: "printed".into(),
                            state: BatchState::InactiveQcPassed,
                        },
                    )
                })
                .collect(),
            units,
        }
    }

    /// A fit, QC-passed storage replacement in its own batch, appended last.
    fn add_storage_replacement(&mut self) {
        self.batches.insert(
            "replacement-batch".into(),
            Batch {
                item_id: "printed".into(),
                state: BatchState::InactiveQcPassed,
            },
        );
        self.units.push(Unit {
            id: "storage-replacement".into(),
            batch_id: "replacement-batch".into(),
            physical: PhysicalState::ReceivedFit,
            credential: Credential::Inactive,
            storage_replacement: true,
        });
    }

    fn record_remaining_fit(&mut self) {
        for unit in &mut self.units[600..] {
            unit.physical = PhysicalState::ReceivedFit;
        }
        self.receipt_revision += 1;
    }

    fn order(&self) -> Order<'_> {
        Order {
            scope: &self.scope,
            receiver_id: "receiver-a",
            order_confirmed: true,
            receipt_revision: self.receipt_revision,
            review: Some(ReceiptReview {
                scope: &self.scope,
                receiver_id: "receiver-a",
                receipt_revision: self.receipt_revision,
            }),
            has_open_discrepancy: false,
            items: &self.items,
            batches: &self.batches,
            units: &self.units,
        }
    }

    fn access<'a>(&'a self, actor_id: &'a str) -> ReceiverAccess<'a> {
        ReceiverAccess {
            scope: &self.scope,
            actor_id,
            can_activate: true,
            has_verified_email: true,
        }
    }
}

fn challenge<'a>(order: &Order<'a>) -> Challenge<'a> {
    Challenge {
        id: "challenge-a",
        scope: order.scope,
        receiver_id: order.receiver_id,
        receipt_revision: order.receipt_revision,
        issued_at_ms: START,
        failed_attempts: 0,
    }
}

fn state<'a>(challenge: Option<&'a Challenge<'a>>) -> ChallengeState<'a> {
    ChallengeState {
        latest: challenge,
        recent_failures: 0,
    }
}

fn operation() -> Operation<'static> {
    Operation {
        key: "operation-a",
        fingerprint: b"synthetic-fingerprint-a",
    }
}

fn request(code: &str) -> ConfirmationRequest<'_> {
    ConfirmationRequest {
        operation: operation(),
        challenge_id: "challenge-a",
        code,
    }
}

fn verify(challenge: &Challenge<'_>, code: &str) -> bool {
    match challenge.id {
        "challenge-a" => code == SYNTHETIC_CODE,
        "challenge-b" => code == REISSUED_CODE,
        "challenge-c" => code == REASSIGNED_CODE,
        _ => false,
    }
}

fn submit<'a>(
    order: &Order<'a>,
    access: &ReceiverAccess<'_>,
    challenge: &Challenge<'_>,
    request: &ConfirmationRequest<'_>,
    now_ms: i64,
) -> Result<ConfirmationDecision<'a>, ActivationError> {
    confirm(
        order,
        access,
        None,
        request,
        &state(Some(challenge)),
        now_ms,
        verify,
    )
}

fn review_changed_receipt<'a>(
    order: &mut Order<'a>,
    access: &ReceiverAccess<'_>,
    stale_revision: u64,
) -> Challenge<'a> {
    let stale = Challenge {
        receipt_revision: stale_revision,
        ..challenge(order)
    };
    order.review = Some(ReceiptReview {
        scope: order.scope,
        receiver_id: order.receiver_id,
        receipt_revision: stale_revision,
    });
    let now_ms = START + 60_000;
    let challenges = state(Some(&stale));
    assert_eq!(
        check_review(order, access, stale_revision),
        Err(ActivationError::ReviewRequired)
    );
    assert_eq!(
        check_issue(order, access, false, &challenges, now_ms),
        Err(ActivationError::ReviewRequired)
    );

    order.review = Some(check_review(order, access, order.receipt_revision).unwrap());
    assert_eq!(
        submit(order, access, &stale, &request(SYNTHETIC_CODE), now_ms),
        Err(ActivationError::InvalidChallenge)
    );
    assert_eq!(
        check_issue(order, access, false, &challenges, now_ms),
        Ok(())
    );
    Challenge {
        id: "challenge-b",
        issued_at_ms: now_ms,
        ..challenge(order)
    }
}

#[test]
fn split_delivery_needs_all_1000_fit_units_in_the_receipt() {
    let mut fixture = Fixture::split_order();
    assert_eq!(
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::IncompleteReceipt),
    );
    let partial_challenge = challenge(&fixture.order());
    assert_eq!(
        confirm(
            &fixture.order(),
            &fixture.access("receiver-a"),
            None,
            &request(SYNTHETIC_CODE),
            &state(Some(&partial_challenge)),
            START,
            verify
        ),
        Err(ActivationError::IncompleteReceipt),
    );

    let stale_revision = fixture.receipt_revision;
    fixture.record_remaining_fit();
    let mut order = fixture.order();
    let access = fixture.access("receiver-a");
    let issued = review_changed_receipt(&mut order, &access, stale_revision);
    let current = ConfirmationRequest {
        challenge_id: issued.id,
        ..request(REISSUED_CODE)
    };
    let Ok(ConfirmationDecision::Activate(plan)) =
        submit(&order, &access, &issued, &current, issued.issued_at_ms)
    else {
        panic!("complete order must activate");
    };
    assert_eq!(plan.batch_ids, BTreeSet::from(["batch-a", "batch-b"]));
    assert_eq!(plan.unit_ids.len(), 1000);
}

#[test]
fn an_open_discrepancy_or_duplicate_unit_prevents_activation() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let mut order = fixture.order();
    order.has_open_discrepancy = true;
    assert_eq!(
        check_issue(
            &order,
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::OpenDiscrepancy),
    );

    fixture.units[999].id = fixture.units[0].id.clone();
    assert_eq!(
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::InvalidStock),
    );
}

#[test]
fn wrong_per_item_stock_and_pending_qc_prevent_issuance() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    fixture.items.get_mut("printed").unwrap().quantity = 999;
    fixture.items.insert(
        "short".into(),
        Item {
            quantity: 1,
            cancelled: false,
            requires_qr: true,
        },
    );
    assert_eq!(
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::IncompleteReceipt),
    );

    fixture.batches.get_mut("batch-a").unwrap().state = BatchState::Pending;
    assert_eq!(
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::InvalidStock),
    );
}

#[test]
fn replacement_counts_only_after_fit_receipt_and_cancelled_stock_stays_out() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    fixture.units[0].credential = Credential::Revoked;
    fixture.items.insert(
        "cancelled".into(),
        Item {
            quantity: 1,
            cancelled: true,
            requires_qr: true,
        },
    );
    fixture.items.insert(
        "plain".into(),
        Item {
            quantity: 1,
            cancelled: false,
            requires_qr: false,
        },
    );
    for (id, item_id, batch_state) in [
        ("cancelled-batch", "cancelled", BatchState::Revoked),
        ("plain-batch", "plain", BatchState::InactiveQcPassed),
    ] {
        fixture.batches.insert(
            id.into(),
            Batch {
                item_id: item_id.into(),
                state: batch_state,
            },
        );
    }
    fixture.units.extend([
        Unit {
            id: "cancelled-unit".into(),
            batch_id: "cancelled-batch".into(),
            physical: PhysicalState::ReceivedFit,
            credential: Credential::Inactive,
            storage_replacement: false,
        },
        Unit {
            id: "plain-unit".into(),
            batch_id: "plain-batch".into(),
            physical: PhysicalState::ReceivedFit,
            credential: Credential::None,
            storage_replacement: false,
        },
        Unit {
            id: "replacement".into(),
            batch_id: "batch-a".into(),
            physical: PhysicalState::AwaitingFitReceipt,
            credential: Credential::Inactive,
            storage_replacement: false,
        },
    ]);
    assert_eq!(
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::IncompleteReceipt),
    );
    let stale_revision = fixture.receipt_revision;
    fixture.units.last_mut().unwrap().physical = PhysicalState::ReceivedFit;
    fixture.receipt_revision += 1;
    let mut order = fixture.order();
    let access = fixture.access("receiver-a");
    let issued = review_changed_receipt(&mut order, &access, stale_revision);
    let current = ConfirmationRequest {
        challenge_id: issued.id,
        ..request(REISSUED_CODE)
    };
    let Ok(ConfirmationDecision::Activate(plan)) =
        submit(&order, &access, &issued, &current, issued.issued_at_ms)
    else {
        panic!("fit replacement completes the order");
    };
    assert_eq!(plan.unit_ids.len(), 1001);
    assert!(plan.unit_ids.contains(&"replacement"));
    assert!(plan.unit_ids.contains(&"plain-unit"));
    assert!(!plan.unit_ids.contains(&"fixture-unit-1"));
    assert!(!plan.unit_ids.contains(&"cancelled-unit"));
    assert_eq!(
        plan.batch_ids,
        BTreeSet::from(["batch-a", "batch-b", "plain-batch"])
    );
}

#[test]
fn storage_damage_before_confirmation_keeps_receipt_complete_and_unit_inactive() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let scope = fixture.scope.clone();
    let issued = Challenge {
        id: "challenge-a",
        scope: &scope,
        receiver_id: "receiver-a",
        receipt_revision: fixture.receipt_revision,
        issued_at_ms: START,
        failed_attempts: 0,
    };
    // Reported after the review and the code: one UID already revoked, one not yet.
    for (unit, credential) in fixture
        .units
        .iter_mut()
        .zip([Credential::Revoked, Credential::Inactive])
    {
        unit.physical = PhysicalState::DamagedInStorage;
        unit.credential = credential;
    }

    let order = fixture.order();
    let access = fixture.access("receiver-a");
    assert_eq!(
        check_issue(
            &order,
            &access,
            false,
            &state(Some(&issued)),
            START + RESEND_COOLDOWN_MS
        ),
        Ok(()),
    );
    let Ok(ConfirmationDecision::Activate(plan)) =
        submit(&order, &access, &issued, &request(SYNTHETIC_CODE), START)
    else {
        panic!("storage damage must not hold the order");
    };
    assert_eq!(plan.unit_ids.len(), 998);
    assert!(!plan.unit_ids.contains(&"fixture-unit-1"));
    assert!(!plan.unit_ids.contains(&"fixture-unit-2"));
    assert_eq!(plan.batch_ids, BTreeSet::from(["batch-a", "batch-b"]));
    assert!(!ready_for_exchange(
        true,
        &fixture.items["printed"],
        BatchState::Active,
        &Unit {
            id: "damaged".into(),
            batch_id: "batch-a".into(),
            physical: PhysicalState::DamagedInStorage,
            credential: Credential::Active,
            storage_replacement: false,
        },
        false
    ));

    // A batch whose units are all damaged still belongs to the confirmed order.
    for unit in &mut fixture.units[600..] {
        unit.physical = PhysicalState::DamagedInStorage;
    }
    let Ok(ConfirmationDecision::Activate(plan)) = submit(
        &fixture.order(),
        &fixture.access("receiver-a"),
        &issued,
        &request(SYNTHETIC_CODE),
        START,
    ) else {
        panic!("a fully damaged batch must not hold the order");
    };
    assert_eq!(plan.unit_ids.len(), 598);
    assert_eq!(plan.batch_ids, BTreeSet::from(["batch-a", "batch-b"]));

    let attempt = |fixture: &Fixture| {
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START,
        )
    };
    for credential in [Credential::Active, Credential::None] {
        fixture.units[0].credential = credential;
        assert_eq!(attempt(&fixture), Err(ActivationError::InvalidStock));
    }
    // A corrected inspection is a receipt shortage, unlike storage damage.
    fixture.units[0].credential = Credential::Revoked;
    fixture.units[0].physical = PhysicalState::Unavailable;
    assert_eq!(attempt(&fixture), Err(ActivationError::IncompleteReceipt));

    fixture.items.get_mut("printed").unwrap().requires_qr = false;
    for unit in &mut fixture.units {
        unit.credential = Credential::None;
    }
    fixture.units[0].physical = PhysicalState::DamagedInStorage;
    assert_eq!(attempt(&fixture), Ok(()));
}

#[test]
fn storage_replacement_cannot_mask_a_real_shortage() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    fixture.units[0].physical = PhysicalState::DamagedInStorage;
    fixture.units[1].physical = PhysicalState::AwaitingFitReceipt;
    fixture.add_storage_replacement();
    {
        let order = fixture.order();
        let access = fixture.access("receiver-a");
        let issued = challenge(&order);
        assert_eq!(
            submit(&order, &access, &issued, &request(SYNTHETIC_CODE), START),
            Err(ActivationError::IncompleteReceipt),
        );
    }

    fixture.units[1].physical = PhysicalState::ReceivedFit;
    let order = fixture.order();
    let access = fixture.access("receiver-a");
    let issued = challenge(&order);
    let Ok(ConfirmationDecision::Activate(plan)) =
        submit(&order, &access, &issued, &request(SYNTHETIC_CODE), START)
    else {
        panic!("a storage replacement must not hold a complete order");
    };
    assert_eq!(plan.unit_ids.len(), 999);
    assert!(!plan.unit_ids.contains(&"storage-replacement"));
    assert_eq!(plan.batch_ids, BTreeSet::from(["batch-a", "batch-b"]));
}

#[test]
fn revoking_a_storage_replacement_keeps_the_issued_code_valid() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    fixture.units[0].physical = PhysicalState::DamagedInStorage;
    fixture.add_storage_replacement();
    let scope = fixture.scope.clone();
    let issued = Challenge {
        id: "challenge-a",
        scope: &scope,
        receiver_id: "receiver-a",
        receipt_revision: fixture.receipt_revision,
        issued_at_ms: START,
        failed_attempts: 0,
    };

    // Revoked after the code went out, without a new receipt revision.
    for (credential, batch_state) in [
        (Credential::Revoked, BatchState::InactiveQcPassed),
        (Credential::Inactive, BatchState::Revoked),
        (Credential::Revoked, BatchState::Revoked),
    ] {
        fixture.units.last_mut().unwrap().credential = credential;
        fixture.batches.get_mut("replacement-batch").unwrap().state = batch_state;
        let order = fixture.order();
        let access = fixture.access("receiver-a");
        let Ok(ConfirmationDecision::Activate(plan)) =
            submit(&order, &access, &issued, &request(SYNTHETIC_CODE), START)
        else {
            panic!("a revoked replacement must not hold the order");
        };
        assert_eq!(plan.unit_ids.len(), 999);
        assert!(!plan.unit_ids.contains(&"storage-replacement"));
        assert_eq!(plan.batch_ids, BTreeSet::from(["batch-a", "batch-b"]));
    }
}

#[test]
fn only_the_designated_verified_receiver_in_scope_can_issue_or_confirm() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let order = fixture.order();
    let foreign = Scope {
        activity_id: "other-activity".into(),
        ..fixture.scope.clone()
    };
    let foreign_org = Scope {
        organizer_id: "other-organizer".into(),
        ..fixture.scope.clone()
    };
    for access in [
        fixture.access("receiver-b"),
        ReceiverAccess {
            can_activate: false,
            ..fixture.access("receiver-a")
        },
        ReceiverAccess {
            has_verified_email: false,
            ..fixture.access("receiver-a")
        },
        ReceiverAccess {
            scope: &foreign,
            ..fixture.access("receiver-a")
        },
        ReceiverAccess {
            scope: &foreign_org,
            ..fixture.access("receiver-a")
        },
    ] {
        assert_eq!(
            check_review(&order, &access, order.receipt_revision),
            Err(ActivationError::Forbidden),
        );
        assert_eq!(
            check_issue(&order, &access, false, &state(None), START),
            Err(ActivationError::Forbidden)
        );
        assert_eq!(
            confirm(
                &order,
                &access,
                None,
                &request(SYNTHETIC_CODE),
                &state(Some(&challenge(&order))),
                START,
                verify
            ),
            Err(ActivationError::Forbidden),
        );
    }
}

#[test]
fn challenge_cannot_be_used_for_another_order_with_the_same_receiver_and_revision() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let foreign_order = Scope {
        order_id: "other-order".into(),
        ..fixture.scope.clone()
    };
    let order = fixture.order();
    let foreign_challenge = Challenge {
        scope: &foreign_order,
        ..challenge(&order)
    };
    let challenges = state(Some(&foreign_challenge));
    let access = fixture.access("receiver-a");
    assert_eq!(
        check_issue(&order, &access, false, &challenges, START),
        Err(ActivationError::InvalidChallenge),
    );
    assert_eq!(
        confirm(
            &order,
            &access,
            None,
            &request(SYNTHETIC_CODE),
            &challenges,
            START,
            |_, _| panic!("foreign challenge must be rejected before verification")
        ),
        Err(ActivationError::InvalidChallenge),
    );
}

#[test]
fn replacement_receiver_reviews_all_shipments_and_old_revision_cannot_confirm() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let mut order = fixture.order();
    let old = challenge(&order);
    let assignment = ReceiverAssignment {
        scope: &fixture.scope,
        can_assign: true,
        receiver_id: "receiver-b",
        receiver_can_activate: true,
    };
    assert_eq!(check_assignment(&order, &assignment, false), Ok(()));
    order.receiver_id = "receiver-b";
    order.receipt_revision += 1;
    let access = fixture.access("receiver-b");
    assert_eq!(
        check_issue(&order, &access, false, &state(Some(&old)), START + 60_000),
        Err(ActivationError::ReviewRequired),
    );
    order.review.as_mut().unwrap().receipt_revision = order.receipt_revision;
    assert_eq!(
        check_issue(&order, &access, false, &state(Some(&old)), START + 60_000),
        Err(ActivationError::ReviewRequired),
    );
    assert_eq!(
        check_review(
            &order,
            &fixture.access("receiver-a"),
            order.receipt_revision
        ),
        Err(ActivationError::Forbidden),
    );
    order.review = Some(check_review(&order, &access, order.receipt_revision).unwrap());
    assert_eq!(
        confirm(
            &order,
            &fixture.access("receiver-a"),
            None,
            &request(SYNTHETIC_CODE),
            &state(Some(&old)),
            START + 60_000,
            verify
        ),
        Err(ActivationError::Forbidden),
    );
    assert_eq!(
        check_issue(&order, &access, false, &state(Some(&old)), START + 60_000),
        Ok(())
    );
    let new = Challenge {
        id: "challenge-b",
        issued_at_ms: START + 60_000,
        ..challenge(&order)
    };
    let old_code = ConfirmationRequest {
        challenge_id: new.id,
        ..request(SYNTHETIC_CODE)
    };
    assert_eq!(
        submit(&order, &access, &new, &old_code, new.issued_at_ms),
        Ok(ConfirmationDecision::RecordFailedAttempt),
    );
    let current = ConfirmationRequest {
        challenge_id: new.id,
        ..request(REISSUED_CODE)
    };
    assert!(matches!(
        confirm(
            &order,
            &access,
            None,
            &current,
            &state(Some(&new)),
            START + 60_000,
            verify
        ),
        Ok(ConfirmationDecision::Activate(_)),
    ));

    order.receipt_revision += 1;
    order.review = Some(check_review(&order, &access, order.receipt_revision).unwrap());
    assert_eq!(
        confirm(
            &order,
            &access,
            None,
            &current,
            &state(Some(&new)),
            START + 60_001,
            verify
        ),
        Err(ActivationError::InvalidChallenge),
    );
}

#[test]
fn code_issue_and_confirmation_enforce_time_and_attempt_boundaries() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let order = fixture.order();
    let access = fixture.access("receiver-a");
    let mut issued = challenge(&order);
    assert_eq!(
        check_issue(
            &order,
            &access,
            false,
            &state(Some(&issued)),
            START + 59_999
        ),
        Err(ActivationError::ResendCooldown)
    );
    assert_eq!(
        check_issue(
            &order,
            &access,
            false,
            &state(Some(&issued)),
            START + 60_000
        ),
        Ok(())
    );
    for code in ["04201", "１２３４５６", "002401"] {
        assert_eq!(
            confirm(
                &order,
                &access,
                None,
                &request(code),
                &state(Some(&issued)),
                START,
                verify
            ),
            Ok(ConfirmationDecision::RecordFailedAttempt),
        );
    }

    issued.failed_attempts = 4;
    assert!(matches!(
        confirm(
            &order,
            &access,
            None,
            &request(SYNTHETIC_CODE),
            &state(Some(&issued)),
            START + 899_999,
            verify
        ),
        Ok(ConfirmationDecision::Activate(_)),
    ));
    assert_eq!(
        confirm(
            &order,
            &access,
            None,
            &request(SYNTHETIC_CODE),
            &state(Some(&issued)),
            START + 900_000,
            verify
        ),
        Err(ActivationError::InvalidChallenge),
    );
    issued.failed_attempts = 5;
    assert_eq!(
        confirm(
            &order,
            &access,
            None,
            &request(SYNTHETIC_CODE),
            &state(Some(&issued)),
            START,
            verify
        ),
        Err(ActivationError::AttemptLimit),
    );

    let resent = Challenge {
        id: "challenge-b",
        issued_at_ms: START + 60_000,
        ..challenge(&order)
    };
    let old_code = ConfirmationRequest {
        challenge_id: resent.id,
        ..request(SYNTHETIC_CODE)
    };
    assert_eq!(
        submit(&order, &access, &resent, &old_code, resent.issued_at_ms),
        Ok(ConfirmationDecision::RecordFailedAttempt),
    );
    let resend_request = ConfirmationRequest {
        challenge_id: resent.id,
        ..request(REISSUED_CODE)
    };
    assert!(matches!(
        submit(
            &order,
            &access,
            &resent,
            &resend_request,
            resent.issued_at_ms
        ),
        Ok(ConfirmationDecision::Activate(_)),
    ));
    let limited = ChallengeState {
        recent_failures: 10,
        ..state(Some(&resent))
    };
    assert_eq!(
        check_issue(&order, &access, false, &limited, START + 120_000),
        Err(ActivationError::AttemptLimit)
    );
    assert_eq!(
        confirm(
            &order,
            &access,
            None,
            &resend_request,
            &limited,
            START + 60_000,
            verify
        ),
        Err(ActivationError::AttemptLimit),
    );
    assert_eq!(
        confirm(
            &order,
            &access,
            None,
            &request(SYNTHETIC_CODE),
            &state(Some(&resent)),
            START + 60_000,
            verify
        ),
        Err(ActivationError::InvalidChallenge),
    );
}

#[test]
fn resend_then_receiver_change_rejects_every_recently_issued_code() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    let mut order = fixture.order();
    let original_access = fixture.access("receiver-a");
    let receiver = fixture.access("receiver-b");
    let first = challenge(&order);
    let resend_at = START + RESEND_COOLDOWN_MS;
    assert_eq!(
        check_issue(
            &order,
            &original_access,
            false,
            &state(Some(&first)),
            resend_at
        ),
        Ok(()),
    );
    let second = Challenge {
        id: "challenge-b",
        issued_at_ms: resend_at,
        ..challenge(&order)
    };
    assert_eq!(
        check_new_code(
            order.scope,
            REISSUED_CODE,
            std::slice::from_ref(&first),
            resend_at,
            verify
        ),
        Ok(()),
    );

    let assignment = ReceiverAssignment {
        scope: order.scope,
        can_assign: true,
        receiver_id: receiver.actor_id,
        receiver_can_activate: true,
    };
    assert_eq!(check_assignment(&order, &assignment, false), Ok(()));
    order.receiver_id = receiver.actor_id;
    order.receipt_revision += 1;
    order.review = Some(check_review(&order, &receiver, order.receipt_revision).unwrap());
    let history = [first, second];
    let issue_at = resend_at + RESEND_COOLDOWN_MS;
    assert_eq!(
        check_issue(
            &order,
            &receiver,
            false,
            &state(Some(&history[1])),
            issue_at
        ),
        Ok(()),
    );
    for code in [SYNTHETIC_CODE, REISSUED_CODE] {
        assert_eq!(
            check_new_code(order.scope, code, &history, issue_at, verify),
            Err(ActivationError::RecentCodeReuse),
        );
    }
    assert_eq!(
        check_new_code(order.scope, REASSIGNED_CODE, &history, issue_at, verify),
        Ok(()),
    );
    let current = Challenge {
        id: "challenge-c",
        issued_at_ms: issue_at,
        ..challenge(&order)
    };
    for code in [SYNTHETIC_CODE, REISSUED_CODE] {
        let attempt = ConfirmationRequest {
            challenge_id: current.id,
            ..request(code)
        };
        assert_eq!(
            submit(&order, &receiver, &current, &attempt, issue_at),
            Ok(ConfirmationDecision::RecordFailedAttempt),
        );
    }
    let attempt = ConfirmationRequest {
        challenge_id: current.id,
        ..request(REASSIGNED_CODE)
    };
    assert!(matches!(
        submit(&order, &receiver, &current, &attempt, issue_at),
        Ok(ConfirmationDecision::Activate(_)),
    ));

    let first_expiry = START + CODE_LIFETIME_MS;
    assert_eq!(
        check_new_code(
            order.scope,
            SYNTHETIC_CODE,
            &history,
            first_expiry - 1,
            verify
        ),
        Err(ActivationError::RecentCodeReuse),
    );
    assert_eq!(
        check_new_code(order.scope, SYNTHETIC_CODE, &history, first_expiry, verify),
        Ok(()),
    );
    assert_eq!(
        check_new_code(order.scope, REISSUED_CODE, &history, first_expiry, verify),
        Err(ActivationError::RecentCodeReuse),
    );
}

#[test]
fn confirmation_replay_returns_original_result_after_code_consumption() {
    let fixture = Fixture::split_order();
    let prior = Confirmation {
        id: "confirmation-a",
        scope: &fixture.scope,
        receiver_id: "receiver-a",
        operation: operation(),
    };
    let order = fixture.order();
    let access = fixture.access("receiver-a");
    let now = START + 900_000;
    let replay = |request: &ConfirmationRequest<'_>| {
        confirm(
            &order,
            &access,
            Some(&prior),
            request,
            &state(None),
            now,
            |_, _| panic!("receipt already committed"),
        )
    };
    assert_eq!(
        replay(&request(SYNTHETIC_CODE)),
        Ok(ConfirmationDecision::Replay(prior.id))
    );
    let mut changed = request("999999");
    changed.operation.fingerprint = b"synthetic-fingerprint-b";
    assert_eq!(replay(&changed), Err(ActivationError::OperationConflict));
    changed.operation.key = "operation-b";
    assert_eq!(replay(&changed), Err(ActivationError::AlreadyConfirmed));
    assert_eq!(
        check_issue(&order, &access, true, &state(None), now),
        Err(ActivationError::AlreadyConfirmed)
    );
    let assignment = ReceiverAssignment {
        scope: &fixture.scope,
        can_assign: true,
        receiver_id: "receiver-b",
        receiver_can_activate: true,
    };
    assert_eq!(
        check_assignment(&order, &assignment, true),
        Err(ActivationError::AlreadyConfirmed)
    );
    assert_eq!(
        check_assignment(
            &order,
            &ReceiverAssignment {
                can_assign: false,
                ..assignment
            },
            false
        ),
        Err(ActivationError::Forbidden)
    );
    assert_eq!(
        check_assignment(
            &order,
            &ReceiverAssignment {
                receiver_can_activate: false,
                ..assignment
            },
            false
        ),
        Err(ActivationError::Forbidden)
    );
}

#[test]
fn fully_cancelled_order_cannot_issue_a_challenge() {
    let mut fixture = Fixture::split_order();
    fixture.record_remaining_fit();
    fixture.items.get_mut("printed").unwrap().cancelled = true;
    assert_eq!(
        check_issue(
            &fixture.order(),
            &fixture.access("receiver-a"),
            false,
            &state(None),
            START
        ),
        Err(ActivationError::OrderNotReady),
    );
}

#[test]
fn exchange_stock_requires_confirmation_active_qr_fit_and_unbound() {
    let mut fixture = Fixture::split_order();
    let item = &fixture.items["printed"];
    let unit = &mut fixture.units[0];
    let active = BatchState::Active;
    unit.credential = Credential::Active;
    assert!(ready_for_exchange(true, item, active, unit, false));
    assert!(!ready_for_exchange(false, item, active, unit, false));
    assert!(!ready_for_exchange(
        true,
        item,
        BatchState::InactiveQcPassed,
        unit,
        false
    ));
    assert!(!ready_for_exchange(true, item, active, unit, true));
    unit.physical = PhysicalState::Unavailable;
    assert!(!ready_for_exchange(true, item, active, unit, false));
    unit.physical = PhysicalState::ReceivedFit;
    for credential in [Credential::Inactive, Credential::Revoked, Credential::None] {
        unit.credential = credential;
        assert!(!ready_for_exchange(true, item, active, unit, false));
    }
}
