use super::*;

const ACTIVITY: ActivityScope<'_> = ActivityScope {
    organizer_id: "organizer-001",
    activity_id: "activity-001",
};
const OTHER_ACTIVITY: ActivityScope<'_> = ActivityScope {
    activity_id: "activity-002",
    ..ACTIVITY
};
const OTHER_ORGANIZER: ActivityScope<'_> = ActivityScope {
    organizer_id: "organizer-002",
    ..ACTIVITY
};

// 5 Desember 2026, Asia/Jakarta (UTC+07:00).
const GATE_OPEN: i64 = 1_796_464_800_000; // 17.00 WIB
const SCHEDULED_START: i64 = 1_796_468_400_000; // 18.00 WIB
const EARLY_CANCELLATION: i64 = 1_796_469_000_000; // 18.10 WIB
const ACTUAL_START: i64 = 1_796_470_200_000; // 18.30 WIB
const SCHEDULED_END: i64 = 1_796_479_200_000; // 21.00 WIB
const ACTUAL_END: i64 = 1_796_480_400_000; // 21.20 WIB
const REVIEWED: i64 = 1_796_481_000_000; // 21.30 WIB

fn published() -> ActualActivity<'static> {
    ActualActivity {
        scope: ACTIVITY,
        status: ActivityStatus::Published,
        started: None,
        completed: None,
    }
}

fn started() -> ActualActivity<'static> {
    ActualActivity {
        started: Some(record("officer-001", ACTUAL_START)),
        ..published()
    }
}

fn record(actor_id: &str, at_unix_ms: i64) -> ActualRecord {
    ActualRecord {
        actor_id: actor_id.into(),
        at_unix_ms,
    }
}

fn officer(action: ActualAction) -> AssignedOfficer<'static> {
    AssignedOfficer {
        scope: ACTIVITY,
        actor_id: "officer-001",
        action,
    }
}

fn reviewer(scope: ActivityScope<'_>) -> DisputeReviewer<'_> {
    DisputeReviewer {
        scope,
        actor_id: "reviewer-001",
    }
}

#[test]
fn uat_113_gate_and_schedule_pass_before_actual_start() {
    let activity = published();
    let schedule_and_gate = [GATE_OPEN, SCHEDULED_START, EARLY_CANCELLATION, ACTUAL_START];
    assert!(schedule_and_gate.is_sorted());
    assert_eq!(activity.started, None);
    let confirmation = activity.confirm(
        &officer(ActualAction::Start),
        ActualAction::Start,
        ACTUAL_START,
    );
    let Ok(Confirmation::RecordStart(recorded)) = confirmation else {
        panic!("expected the first actual start");
    };
    assert_eq!(recorded, record("officer-001", ACTUAL_START));
    let first_start = ActualActivity {
        started: Some(recorded),
        ..activity
    };
    let replacement = AssignedOfficer {
        actor_id: "officer-002",
        ..officer(ActualAction::Start)
    };
    assert_eq!(
        first_start.confirm(&replacement, ActualAction::Start, SCHEDULED_END),
        Ok(Confirmation::Existing(&record("officer-001", ACTUAL_START)))
    );
}

#[test]
fn cancellation_after_gate_open_can_have_no_actual_start() {
    let activity = ActualActivity {
        status: ActivityStatus::Cancelled,
        ..published()
    };
    assert_eq!(
        activity.confirm(
            &officer(ActualAction::Start),
            ActualAction::Start,
            EARLY_CANCELLATION,
        ),
        Err(ActualError::InvalidStatus)
    );
    assert_eq!(activity.started, None);
    assert_eq!(activity.completed, None);
    assert!(!activity.status.permits_ticket_sales());
}

#[test]
fn uat_110_completion_checks_scope_and_permission_even_on_retry() {
    let assigned = officer(ActualAction::Complete);
    let activity = started();
    let completed = ActualActivity {
        status: ActivityStatus::Completed,
        completed: Some(record("officer-001", ACTUAL_END)),
        ..started()
    };
    for scope in [OTHER_ACTIVITY, OTHER_ORGANIZER] {
        let unassigned = AssignedOfficer { scope, ..assigned };
        for snapshot in [&activity, &completed] {
            assert_eq!(
                snapshot.confirm(&unassigned, ActualAction::Complete, ACTUAL_END),
                Err(ActualError::Forbidden)
            );
        }
    }
    let start_only = officer(ActualAction::Start);
    assert_eq!(
        completed.confirm(&start_only, ActualAction::Complete, REVIEWED),
        Err(ActualError::Forbidden)
    );
    assert_eq!(
        activity.confirm(&assigned, ActualAction::Complete, ACTUAL_END),
        Ok(Confirmation::RecordCompletion(record(
            "officer-001",
            ACTUAL_END
        )))
    );
    let replacement = AssignedOfficer {
        actor_id: "officer-002",
        ..assigned
    };
    assert_eq!(
        completed.confirm(&replacement, ActualAction::Complete, REVIEWED),
        Ok(Confirmation::Existing(&record("officer-001", ACTUAL_END)))
    );
}

#[test]
fn uat_109_payout_signal_and_sales_status_follow_actual_completion() {
    let activity = started();
    assert_eq!(ACTUAL_END - SCHEDULED_END, 20 * 60 * 1_000);
    assert!(activity.status.permits_ticket_sales());
    assert_eq!(activity.completed, None);
    let confirmation = activity.confirm(
        &officer(ActualAction::Complete),
        ActualAction::Complete,
        ACTUAL_END,
    );
    let Ok(Confirmation::RecordCompletion(completed)) = confirmation else {
        panic!("expected the first normal completion");
    };
    let completed = ActualActivity {
        status: ActivityStatus::Completed,
        completed: Some(completed),
        ..activity
    };
    assert!(!completed.status.permits_ticket_sales());
    assert_eq!(completed.completed.unwrap().at_unix_ms, ACTUAL_END);
}

#[test]
fn uat_115_scoped_review_preserves_first_start_and_records_a_finding() {
    let activity = started();
    for scope in [OTHER_ACTIVITY, OTHER_ORGANIZER] {
        let outsider = reviewer(scope);
        assert_eq!(
            activity.reviewable_start(&outsider),
            Err(ActualError::Forbidden)
        );
        assert_eq!(
            activity.review_start(&outsider, "Temuan uji", REVIEWED),
            Err(ActualError::Forbidden)
        );
    }
    let reviewer = reviewer(ACTIVITY);
    assert_eq!(
        activity.reviewable_start(&reviewer),
        Ok(&record("officer-001", ACTUAL_START))
    );
    let finding = "Rekaman operasional sintetis mendukung mulai pukul 18.35 WIB.";
    assert_eq!(
        activity.review_start(&reviewer, finding, REVIEWED),
        Ok(StartReview {
            scope: ACTIVITY,
            original_start_unix_ms: ACTUAL_START,
            review: record("reviewer-001", REVIEWED),
            finding: finding.into(),
        })
    );
    assert_eq!(activity.started, Some(record("officer-001", ACTUAL_START)));
}

#[test]
fn start_requires_published_status_and_start_permission() {
    let assigned = officer(ActualAction::Start);
    for status in [
        ActivityStatus::Draft,
        ActivityStatus::Completed,
        ActivityStatus::Archived,
        ActivityStatus::Cancelled,
    ] {
        let activity = ActualActivity {
            status,
            ..published()
        };
        assert_eq!(
            activity.confirm(&assigned, ActualAction::Start, ACTUAL_START),
            Err(ActualError::InvalidStatus)
        );
        assert!(!activity.status.permits_ticket_sales());
        assert_eq!(activity.started, None);
        assert_eq!(activity.completed, None);
    }
    let wrong_permission = officer(ActualAction::Complete);
    assert_eq!(
        published().confirm(&wrong_permission, ActualAction::Start, ACTUAL_START),
        Err(ActualError::Forbidden)
    );
}

#[test]
fn completion_requires_start_and_allows_the_same_clock_tick() {
    let assigned = officer(ActualAction::Complete);
    assert_eq!(
        published().confirm(&assigned, ActualAction::Complete, ACTUAL_END),
        Err(ActualError::MissingStart)
    );
    assert_eq!(
        started().confirm(&assigned, ActualAction::Complete, ACTUAL_START - 1),
        Err(ActualError::InvalidTime)
    );
    assert_eq!(
        started().confirm(&assigned, ActualAction::Complete, ACTUAL_START),
        Ok(Confirmation::RecordCompletion(record(
            "officer-001",
            ACTUAL_START
        )))
    );
    let cancelled = ActualActivity {
        status: ActivityStatus::Cancelled,
        ..started()
    };
    assert_eq!(
        cancelled.confirm(&assigned, ActualAction::Complete, ACTUAL_END),
        Err(ActualError::InvalidStatus)
    );
    assert_eq!(cancelled.completed, None);
}

#[test]
fn review_requires_a_start_a_valid_clock_and_a_bounded_finding() {
    let reviewer = reviewer(ACTIVITY);
    assert_eq!(
        published().review_start(&reviewer, "Temuan uji", REVIEWED),
        Err(ActualError::MissingStart)
    );
    let activity = started();
    assert_eq!(
        activity.review_start(&reviewer, "Temuan uji", ACTUAL_START - 1),
        Err(ActualError::InvalidTime)
    );
    for invalid in ["  ", &"a".repeat(2_049)] {
        assert_eq!(
            activity.review_start(&reviewer, invalid, REVIEWED),
            Err(ActualError::InvalidFinding)
        );
    }
}
