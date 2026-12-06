use kemxtri_kernel::uuid::Uuid;
use kemxtri_organizer::verification::{
    AppealOutcome, RoundOutcome, VerificationActor, VerificationError, VerificationHistory,
    VerificationRole,
};

const APPLICATION: Uuid = Uuid::from_u128(1);
const FIRST_ROUND: Uuid = Uuid::from_u128(2);
const CORRECTED_ROUND: Uuid = Uuid::from_u128(3);
const OWNER: Uuid = Uuid::from_u128(4);
const REJECTING_REVIEWER: Uuid = Uuid::from_u128(5);
const OTHER_REVIEWER: Uuid = Uuid::from_u128(6);
const EVIDENCE: Uuid = Uuid::from_u128(7);
const REVISION_REQUESTED: i64 = 1_796_180_400_000;
const REJECTED: i64 = 1_796_281_200_000;
const FRIDAY_15_WIB: i64 = 1_796_371_200_000;
const WEDNESDAY_15_WIB: i64 = 1_796_803_200_000;
const FRIDAY_20_WIB: i64 = 1_796_389_200_000;
const THURSDAY_20_WIB: i64 = 1_796_907_600_000;

fn actor(user_id: Uuid, role: VerificationRole) -> VerificationActor {
    VerificationActor {
        application_id: APPLICATION,
        user_id,
        role,
    }
}

fn rejected_after_revision() -> VerificationHistory {
    let mut history = VerificationHistory::new(APPLICATION);
    history
        .record_round_decision(
            actor(OTHER_REVIEWER, VerificationRole::RoundReviewer),
            FIRST_ROUND,
            RoundOutcome::RevisionRequired,
            "Perbarui bukti sintetis",
            REVISION_REQUESTED,
        )
        .unwrap();
    history
        .record_round_decision(
            actor(REJECTING_REVIEWER, VerificationRole::RoundReviewer),
            CORRECTED_ROUND,
            RoundOutcome::Rejected,
            "Bukti sintetis berbeda",
            REJECTED,
        )
        .unwrap();
    history
}

#[test]
fn uat_003_owner_retrieves_both_outcomes_without_consuming_another_appeal() {
    for outcome in [AppealOutcome::Approved, AppealOutcome::RejectionUpheld] {
        let mut history = rejected_after_revision();
        let owner = actor(OWNER, VerificationRole::Owner);
        let submitted = history
            .submit_appeal(
                owner,
                "Tinjau bukti sintetis",
                |actor| {
                    assert_eq!(actor.application_id, APPLICATION);
                    assert_eq!(actor.user_id, OWNER);
                    Some(vec![EVIDENCE])
                },
                FRIDAY_15_WIB,
                |received_at| {
                    assert_eq!(received_at, FRIDAY_15_WIB);
                    Some(WEDNESDAY_15_WIB)
                },
            )
            .unwrap();
        let appeal = submitted.appeal.unwrap();
        assert_eq!(appeal.rejected_round_id, CORRECTED_ROUND);
        assert_eq!(appeal.submitted_by, OWNER);
        assert_eq!(appeal.received_at_ms, FRIDAY_15_WIB);
        assert_eq!(appeal.review_due_at_ms, WEDNESDAY_15_WIB);
        assert!(appeal.decision.is_none());

        let repeated = history
            .submit_appeal(
                owner,
                "Tinjau bukti sintetis",
                |_| panic!("a retry must keep the saved evidence"),
                FRIDAY_20_WIB,
                |_| panic!("a retry must keep the saved deadline"),
            )
            .unwrap();
        assert_eq!(repeated.appeal.unwrap().review_due_at_ms, WEDNESDAY_15_WIB);

        assert_eq!(
            history
                .decide_appeal(
                    actor(REJECTING_REVIEWER, VerificationRole::AppealReviewer),
                    outcome,
                    "Alasan banding sintetis",
                    WEDNESDAY_15_WIB,
                )
                .unwrap_err(),
            VerificationError::OriginalReviewer
        );
        let reviewer = actor(OTHER_REVIEWER, VerificationRole::AppealReviewer);
        assert_eq!(
            history
                .decide_appeal(reviewer, outcome, "Alasan banding sintetis", REJECTED)
                .unwrap_err(),
            VerificationError::DecisionBeforeAppeal
        );
        history
            .decide_appeal(
                reviewer,
                outcome,
                "Alasan banding sintetis",
                WEDNESDAY_15_WIB,
            )
            .unwrap();
        history
            .decide_appeal(
                reviewer,
                outcome,
                "Alasan banding sintetis",
                THURSDAY_20_WIB,
            )
            .unwrap();
        assert_eq!(
            history
                .decide_appeal(reviewer, outcome, "Alasan berbeda", THURSDAY_20_WIB)
                .unwrap_err(),
            VerificationError::DecisionConflict
        );

        let repeated = history
            .submit_appeal(
                owner,
                "Banding kedua",
                |_| panic!("a later submission must keep the saved evidence"),
                THURSDAY_20_WIB,
                |_| panic!("a different submission must refer to the same appeal"),
            )
            .unwrap();
        let appeal = repeated.appeal.unwrap();
        assert_eq!(appeal.reason, "Tinjau bukti sintetis");
        assert_eq!(appeal.evidence_ids, [EVIDENCE]);
        assert_eq!(appeal.review_due_at_ms, WEDNESDAY_15_WIB);
        let decision = appeal.decision.as_ref().unwrap();
        assert_eq!(decision.outcome, outcome);
        assert_eq!(decision.reviewer_id, OTHER_REVIEWER);
        assert_eq!(decision.reason, "Alasan banding sintetis");
        assert_eq!(decision.decided_at_ms, WEDNESDAY_15_WIB);
        assert_eq!(repeated.rounds.len(), 2);
        assert_eq!(repeated.rounds[0].reason, "Perbarui bukti sintetis");
        assert_eq!(repeated.rounds[1].reason, "Bukti sintetis berbeda");
        assert_eq!(repeated.rounds[1].reviewer_id, REJECTING_REVIEWER);
        assert_eq!(repeated.rounds[1].decided_at_ms, REJECTED);
        assert_eq!(
            history
                .history(owner)
                .unwrap()
                .appeal
                .unwrap()
                .decision
                .as_ref()
                .unwrap()
                .outcome,
            outcome
        );
    }
}

#[test]
fn only_complete_appeals_for_rejected_applications_use_the_shared_deadline() {
    let owner = actor(OWNER, VerificationRole::Owner);
    let mut history = VerificationHistory::new(APPLICATION);
    assert_eq!(
        history
            .submit_appeal(
                owner,
                "Bukti sintetis",
                |_| panic!("an ineligible application cannot submit evidence"),
                FRIDAY_20_WIB,
                |_| panic!("an ineligible application has no appeal deadline"),
            )
            .unwrap_err(),
        VerificationError::AppealIneligible
    );

    let mut history = rejected_after_revision();
    assert_eq!(
        history
            .submit_appeal(
                owner,
                " ",
                |_| Some(vec![]),
                FRIDAY_20_WIB,
                |_| panic!("an incomplete appeal has no deadline"),
            )
            .unwrap_err(),
        VerificationError::IncompleteAppeal
    );
    for reason in ["", "Alasan sintetis"] {
        assert_eq!(
            history
                .submit_appeal(
                    owner,
                    reason,
                    |_| None,
                    FRIDAY_20_WIB,
                    |_| panic!("an invalid evidence reference cannot start the deadline"),
                )
                .unwrap_err(),
            VerificationError::InvalidAppealEvidence
        );
    }
    assert_eq!(
        history
            .submit_appeal(owner, "", |_| Some(vec![EVIDENCE]), FRIDAY_20_WIB, |_| None)
            .unwrap_err(),
        VerificationError::InvalidDeadline
    );
    assert!(history.history(owner).unwrap().appeal.is_none());

    let submitted = history
        .submit_appeal(
            owner,
            "",
            |_| Some(vec![EVIDENCE]),
            FRIDAY_20_WIB,
            |received_at| {
                assert_eq!(received_at, FRIDAY_20_WIB);
                // Fixture for the F02-03 calendar contract with Monday blocked.
                Some(THURSDAY_20_WIB)
            },
        )
        .unwrap();
    assert_eq!(submitted.appeal.unwrap().review_due_at_ms, THURSDAY_20_WIB);
}

#[test]
fn actor_scope_and_decision_replays_preserve_round_history() {
    let mut history = rejected_after_revision();
    let owner = actor(OWNER, VerificationRole::Owner);
    let other_owner = VerificationActor {
        application_id: Uuid::from_u128(8),
        ..owner
    };
    assert_eq!(
        history.history(other_owner).unwrap_err(),
        VerificationError::Forbidden
    );
    assert_eq!(
        history
            .submit_appeal(
                other_owner,
                "Bukti sintetis",
                |_| None,
                FRIDAY_15_WIB,
                |_| None
            )
            .unwrap_err(),
        VerificationError::Forbidden
    );

    let repeated = history
        .record_round_decision(
            actor(OTHER_REVIEWER, VerificationRole::RoundReviewer),
            FIRST_ROUND,
            RoundOutcome::RevisionRequired,
            "Perbarui bukti sintetis",
            FRIDAY_15_WIB,
        )
        .unwrap();
    assert_eq!(repeated.rounds.len(), 2);
    assert_eq!(repeated.rounds[0].decided_at_ms, REVISION_REQUESTED);
    assert_eq!(
        history
            .record_round_decision(
                actor(REJECTING_REVIEWER, VerificationRole::RoundReviewer),
                CORRECTED_ROUND,
                RoundOutcome::Approved,
                "Perubahan sintetis",
                FRIDAY_15_WIB,
            )
            .unwrap_err(),
        VerificationError::DecisionConflict
    );

    let round_reviewer = actor(REJECTING_REVIEWER, VerificationRole::RoundReviewer);
    assert_eq!(
        history
            .submit_appeal(
                round_reviewer,
                "Bukti sintetis",
                |_| None,
                FRIDAY_15_WIB,
                |_| None
            )
            .unwrap_err(),
        VerificationError::Forbidden
    );
    history
        .submit_appeal(
            owner,
            "Alasan sintetis",
            |_| Some(vec![]),
            FRIDAY_15_WIB,
            |_| Some(WEDNESDAY_15_WIB),
        )
        .unwrap();
    assert!(history.history(round_reviewer).unwrap().appeal.is_none());
    assert_eq!(
        history
            .decide_appeal(
                owner,
                AppealOutcome::Approved,
                "Alasan sintetis",
                WEDNESDAY_15_WIB
            )
            .unwrap_err(),
        VerificationError::Forbidden
    );
    assert_eq!(
        history
            .decide_appeal(
                actor(OTHER_REVIEWER, VerificationRole::RoundReviewer),
                AppealOutcome::Approved,
                "Alasan sintetis",
                WEDNESDAY_15_WIB,
            )
            .unwrap_err(),
        VerificationError::Forbidden
    );
    assert!(
        history
            .history(owner)
            .unwrap()
            .appeal
            .unwrap()
            .decision
            .is_none()
    );
}
