use super::*;

const DAY_0: i64 = 1_796_456_123_456;
const ORGANIZER: &str = "org-fixture-a";
const APPLICATION: &str = "application-fixture-a";
const BUYER: &str = "buyer-fixture-a";
const ACCOUNT: &str = "account-fixture-a";

fn day(days: i64) -> i64 {
    DAY_0 + days * 86_400_000
}

#[test]
fn copies_expire_ninety_days_after_the_final_appeal() {
    let application = |finalized_at_ms| RetainedData::VerificationCopies {
        organizer_id: ORGANIZER,
        application_id: APPLICATION,
        finalized_at_ms,
    };
    assert_eq!(
        decide(application(None), None, day(95)),
        Decision::AwaitingTrigger
    );

    for (finalized, expiry) in [(day(0), day(90)), (day(10), day(100))] {
        let data = application(Some(finalized));
        assert_eq!(
            decide(data, None, expiry - 1),
            Decision::KeepUntil { due_at_ms: expiry }
        );
        assert_eq!(
            decide(data, None, expiry),
            Decision::Delete { due_at_ms: expiry }
        );
        assert_eq!(
            decide(data, None, expiry + 1),
            Decision::Delete { due_at_ms: expiry }
        );
    }
}

#[test]
fn refund_and_payout_defer_their_own_thirty_day_clocks() {
    let buyer = |closed_at_ms, transactions| RetainedData::BuyerProfile {
        user_id: BUYER,
        closed_at_ms,
        transactions,
    };
    let payout = |deactivated_at_ms, transactions| RetainedData::PayoutAccount {
        organizer_id: ORGANIZER,
        account_id: ACCOUNT,
        deactivated_at_ms,
        transactions,
    };
    let settled = |last_at_ms| Transactions::Settled { last_at_ms };

    for data in [
        buyer(None, settled(Some(day(10)))),
        payout(None, settled(Some(day(10)))),
        buyer(Some(day(0)), Transactions::Pending),
        payout(Some(day(0)), Transactions::Pending),
    ] {
        assert_eq!(decide(data, None, day(40)), Decision::AwaitingTrigger);
    }

    for (last_at_ms, expiry) in [
        (None, day(30)),
        (Some(day(-1)), day(30)),
        (Some(day(10)), day(40)),
    ] {
        for data in [
            buyer(Some(day(0)), settled(last_at_ms)),
            payout(Some(day(0)), settled(last_at_ms)),
        ] {
            assert_eq!(
                decide(data, None, expiry - 1),
                Decision::KeepUntil { due_at_ms: expiry }
            );
            assert_eq!(
                decide(data, None, expiry),
                Decision::Delete { due_at_ms: expiry }
            );
        }
    }
}

#[test]
fn retry_and_restore_use_the_recorded_deletion() {
    let data = RetainedData::BuyerProfile {
        user_id: BUYER,
        closed_at_ms: Some(day(0)),
        transactions: Transactions::Settled {
            last_at_ms: Some(day(10)),
        },
    };
    let backup_profile = Some("synthetic profile payload");
    let mut profile = backup_profile;
    let mut audit = None;
    let apply = |data: RetainedData<'static>,
                 profile: &mut Option<&str>,
                 audit: &mut Option<_>,
                 now_ms| match decide(data, *audit, now_ms) {
        Decision::Delete { .. } => {
            *profile = None;
            *audit = Some(Deletion {
                subject: data.subject(),
                deleted_at_ms: now_ms,
            });
        }
        Decision::EnforceDeletion { deleted_at_ms } => {
            assert_eq!(deleted_at_ms, day(40));
            *profile = None;
        }
        decision => panic!("unexpected fixture decision: {decision:?}"),
    };

    apply(data, &mut profile, &mut audit, day(40));
    assert!(profile.is_none());
    let deletion = audit.expect("first deletion recorded");
    assert_eq!(deletion.deleted_at_ms, day(40));

    apply(data, &mut profile, &mut audit, day(41));
    profile = backup_profile;
    let backup_facts = RetainedData::BuyerProfile {
        user_id: BUYER,
        closed_at_ms: Some(day(0)),
        transactions: Transactions::Pending,
    };
    apply(backup_facts, &mut profile, &mut audit, day(42));
    assert!(profile.is_none());
    assert_eq!(audit, Some(deletion));

    let other_buyer = RetainedData::BuyerProfile {
        user_id: "buyer-fixture-b",
        closed_at_ms: None,
        transactions: Transactions::Settled { last_at_ms: None },
    };
    assert_eq!(
        decide(other_buyer, audit, day(42)),
        Decision::AwaitingTrigger
    );
}

#[test]
fn invalid_deadline_cannot_select_deletion() {
    let data = RetainedData::VerificationCopies {
        organizer_id: ORGANIZER,
        application_id: APPLICATION,
        finalized_at_ms: Some(i64::MAX),
    };
    assert_eq!(decide(data, None, i64::MAX), Decision::InvalidDeadline);
}

#[test]
fn summaries_mask_full_financial_numbers() {
    assert_eq!(mask_financial_number("  "), None);
    for (input, masked) in [
        ("1234", "••••"),
        ("12-34", "••••"),
        ("12.345-6789", "••••6789"),
        ("legacy-fixture-6789", "••••"),
    ] {
        assert_eq!(mask_financial_number(input).as_deref(), Some(masked));
    }
}
