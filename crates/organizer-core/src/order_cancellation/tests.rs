use std::sync::{Barrier, Mutex};
use std::thread;

use super::*;

const ORIGINAL_PAYMENT: &str = "synthetic-pay-0024";
const REFUND_REFERENCE: &str = "synthetic-refund-0025";
const START_REQUEST: &str = "synthetic-start-0026";
const OTHER_START_REQUEST: &str = "synthetic-start-0026-other";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Batch {
    Generated,
    Inactive,
    Revoked,
}

struct Item {
    quantity: u32,
    reserved_uid: u32,
    shipping_allocated: bool,
    cancelled: bool,
    job: Option<JobState>,
    start: JobStart<'static>,
    batch: Option<Batch>,
    units: u32,
}

impl Item {
    fn production_job(&self) -> Option<ProductionJob<'static>> {
        self.job.map(|state| ProductionJob {
            state,
            start: self.start,
        })
    }
}

struct Refund {
    reference: &'static str,
    payment_id: &'static str,
    amounts: RefundAmounts,
    confirmed: bool,
}

struct Fixture {
    order: Order<'static>,
    payment: OriginalPayment<'static>,
    items: [Item; 2],
    refunds: Vec<Refund>,
}

impl Fixture {
    fn confirmed() -> Self {
        Self {
            order: Order {
                state: OrderState::Confirmed,
                first_production_at_ms: None,
            },
            payment: OriginalPayment {
                id: ORIGINAL_PAYMENT,
                currency: "IDR",
                total_minor: 1_050_000,
                shipping_minor: 50_000,
                allocated: RefundAmounts {
                    items_minor: 0,
                    shipping_minor: 0,
                },
            },
            items: [60, 30].map(|quantity| Item {
                quantity,
                reserved_uid: if quantity == 60 { quantity } else { 0 },
                shipping_allocated: true,
                cancelled: false,
                job: None,
                start: JobStart::NotStarted,
                batch: None,
                units: 0,
            }),
            refunds: Vec::new(),
        }
    }

    fn with_batches() -> Self {
        let mut fixture = Self::confirmed();
        fixture.order_confirmed_event();
        fixture.items[0].job = Some(JobState::Approved);
        fixture.items[0].batch = Some(Batch::Inactive);
        fixture.items[1].job = Some(JobState::RevisionRequired);
        fixture
    }

    fn order_confirmed_event(&mut self) {
        for item in &mut self.items {
            if self.order.can_prepare_item(item.cancelled) && item.batch.is_none() {
                item.job = Some(JobState::WaitingForApproval);
                item.batch = Some(Batch::Generated);
                item.units += item.quantity;
            }
        }
    }

    fn cancel(&mut self) -> Result<CancellationDecision<'static>, CancellationRejection> {
        let jobs: Vec<_> = self.items.iter().filter_map(Item::production_job).collect();
        let decision = self.order.cancel(&jobs, Some(&self.payment))?;
        if let CancellationDecision::Apply(cancellation) = decision {
            for item in &mut self.items {
                item.cancelled = true;
                item.reserved_uid = 0;
                item.shipping_allocated = false;
                item.batch = item.batch.map(|_| Batch::Revoked);
                item.job = item.job.map(|_| JobState::Cancelled);
            }
            if let Some(amounts) = cancellation.refund {
                self.refunds.push(Refund {
                    reference: REFUND_REFERENCE,
                    payment_id: cancellation.original_payment_id,
                    amounts,
                    confirmed: false,
                });
            }
            self.order.state = OrderState::Cancelled(Some(cancellation));
        }
        Ok(decision)
    }

    fn start(
        &mut self,
        index: usize,
        current_studio: bool,
        operation_id: &'static str,
        now_ms: i64,
    ) -> Result<StartDecision<'static>, StartRejection> {
        let jobs: Vec<_> = self.items.iter().filter_map(Item::production_job).collect();
        let item = &mut self.items[index];
        let job = item
            .production_job()
            .ok_or(StartRejection::JobUnavailable)?;
        let decision = self.order.start_print(
            current_studio,
            StartTarget {
                job,
                item_cancelled: item.cancelled,
                batch_available: matches!(item.batch, Some(Batch::Generated | Batch::Inactive)),
            },
            &jobs,
            operation_id,
            now_ms,
        )?;
        if let StartDecision::Apply(receipt) = decision {
            item.job = Some(JobState::InProduction);
            item.start = JobStart::Recorded(receipt);
            self.order.first_production_at_ms = Some(receipt.first_production_at_ms);
        }
        Ok(decision)
    }

    fn confirm_refund(&mut self, reference: &str, payment_id: &str) -> bool {
        let Some(refund) = self
            .refunds
            .iter_mut()
            .find(|refund| refund.reference == reference && refund.payment_id == payment_id)
        else {
            return false;
        };
        !std::mem::replace(&mut refund.confirmed, true)
    }
}

#[test]
fn uat024_cancel_releases_capacity_revokes_batches_and_replays_receipt() {
    let mut fixture = Fixture::with_batches();
    let CancellationDecision::Apply(receipt) = fixture.cancel().unwrap() else {
        panic!("first cancellation must apply");
    };
    assert_eq!(fixture.order.state, OrderState::Cancelled(Some(receipt)));
    for item in &fixture.items {
        assert!(item.cancelled);
        assert_eq!(item.reserved_uid, 0);
        assert!(!item.shipping_allocated);
        assert_eq!(item.batch, Some(Batch::Revoked));
        assert_eq!(item.job, Some(JobState::Cancelled));
    }
    assert_eq!(fixture.cancel(), Ok(CancellationDecision::Replay(receipt)));
    assert_eq!(fixture.payment.id, ORIGINAL_PAYMENT);
    assert_eq!(fixture.payment.total_minor, 1_050_000);
    assert_eq!(fixture.refunds.len(), 1);
}

#[test]
fn uat025_full_refund_includes_shipping_and_reuses_the_original_transaction() {
    let mut fixture = Fixture::with_batches();
    let _ = fixture.cancel().unwrap();
    assert_eq!(fixture.refunds[0].payment_id, ORIGINAL_PAYMENT);
    assert_eq!(fixture.refunds[0].amounts.items_minor, 1_000_000);
    assert_eq!(fixture.refunds[0].amounts.shipping_minor, 50_000);
    assert!(!fixture.refunds[0].confirmed);
    assert!(!fixture.confirm_refund(REFUND_REFERENCE, "synthetic-surplus-payment"));
    assert!(!fixture.confirm_refund("unknown-refund", ORIGINAL_PAYMENT));
    assert!(fixture.confirm_refund(REFUND_REFERENCE, ORIGINAL_PAYMENT));
    let _ = fixture.cancel().unwrap();
    assert!(!fixture.confirm_refund(REFUND_REFERENCE, ORIGINAL_PAYMENT));
    assert_eq!(fixture.refunds.len(), 1);
    assert!(fixture.refunds[0].confirmed);
}

#[test]
fn only_refunds_the_balance_after_prior_item_and_shipping_allocations() {
    let mut fixture = Fixture::with_batches();
    fixture.payment.allocated = RefundAmounts {
        items_minor: 25_000,
        shipping_minor: 5_000,
    };
    let _ = fixture.cancel().unwrap();
    assert_eq!(fixture.refunds.len(), 1);
    assert_eq!(fixture.refunds[0].amounts.items_minor, 975_000);
    assert_eq!(fixture.refunds[0].amounts.shipping_minor, 45_000);
}

#[test]
fn zero_balance_cancels_without_a_second_refund() {
    let mut fixture = Fixture::with_batches();
    fixture.payment.allocated = RefundAmounts {
        items_minor: 1_000_000,
        shipping_minor: 50_000,
    };
    let CancellationDecision::Apply(receipt) = fixture.cancel().unwrap() else {
        panic!("first cancellation must apply");
    };
    assert_eq!(receipt.refund, None);
    assert_eq!(receipt.original_payment_id, ORIGINAL_PAYMENT);
    assert_eq!(fixture.cancel(), Ok(CancellationDecision::Replay(receipt)));
    assert!(fixture.refunds.is_empty());
}

#[test]
fn invalid_balance_or_missing_payment_does_not_apply_cancellation() {
    let mut fixture = Fixture::with_batches();
    for wrong_amount in [-1, i64::MIN, i64::MAX, 1_000_001] {
        fixture.payment.allocated.items_minor = wrong_amount;
        assert_eq!(
            fixture.cancel(),
            Err(CancellationRejection::InvalidRefundBalance)
        );
    }
    assert_eq!(
        fixture.order.cancel(&[], None),
        Err(CancellationRejection::NoVerifiedPayment)
    );
    assert_eq!(fixture.order.state, OrderState::Confirmed);
    assert_eq!(fixture.items[0].reserved_uid, 60);
    assert_eq!(fixture.items[0].batch, Some(Batch::Inactive));
    assert!(fixture.refunds.is_empty());
}

#[test]
fn uat026_cancel_first_rejects_current_and_delayed_legacy_starts() {
    let mut fixture = Fixture::with_batches();
    assert_eq!(
        fixture.start(0, false, START_REQUEST, 10),
        Err(StartRejection::ClientRequiresUpgrade)
    );
    let _ = fixture.cancel().unwrap();
    assert_eq!(
        fixture.start(0, true, START_REQUEST, 11),
        Err(StartRejection::JobUnavailable)
    );
    assert_eq!(
        fixture.start(0, false, START_REQUEST, 12),
        Err(StartRejection::ClientRequiresUpgrade)
    );
    assert_eq!(fixture.order.first_production_at_ms, None);
    assert_eq!(fixture.refunds.len(), 1);
}

#[test]
fn uat026_start_first_closes_cutoff_for_all_items_and_later_job_states() {
    let mut fixture = Fixture::with_batches();
    assert_eq!(
        fixture.start(1, true, OTHER_START_REQUEST, 9),
        Err(StartRejection::JobNotApproved)
    );
    assert!(matches!(
        fixture.start(0, true, START_REQUEST, 10),
        Ok(StartDecision::Apply(_))
    ));
    assert_eq!(
        fixture.start(0, true, OTHER_START_REQUEST, 11),
        Err(StartRejection::JobAlreadyStarted)
    );
    assert_eq!(fixture.items[1].job, Some(JobState::RevisionRequired));
    for job in [
        JobState::InProduction,
        JobState::QualityCheck,
        JobState::Cancelled,
    ] {
        fixture.items[0].job = Some(job);
        assert_eq!(
            fixture.cancel(),
            Err(CancellationRejection::ProductionStarted)
        );
    }
    fixture.items[1].job = Some(JobState::Approved);
    assert_eq!(
        fixture.start(1, true, OTHER_START_REQUEST, 12),
        Ok(StartDecision::Apply(StartReceipt {
            operation_id: OTHER_START_REQUEST,
            job_started_at_ms: 12,
            first_production_at_ms: 10,
        }))
    );
    assert_eq!(fixture.order.first_production_at_ms, Some(10));
    assert!(fixture.refunds.is_empty());
    assert_eq!(fixture.items[0].reserved_uid, 60);
}

#[test]
fn uat026_quality_check_cannot_be_cancelled_when_cutoff_field_is_missing() {
    let mut fixture = Fixture::with_batches();
    fixture.items[0].job = Some(JobState::QualityCheck);
    assert_eq!(fixture.order.first_production_at_ms, None);
    assert_eq!(
        fixture.cancel(),
        Err(CancellationRejection::ProductionStarted)
    );
    assert!(fixture.refunds.is_empty());
}

#[test]
fn lost_start_response_replays_the_same_receipt_without_another_transition() {
    let mut fixture = Fixture::with_batches();
    let StartDecision::Apply(original) = fixture.start(0, true, START_REQUEST, 10).unwrap() else {
        panic!("first start must apply");
    };
    assert_eq!(
        fixture.start(0, true, START_REQUEST, 11),
        Ok(StartDecision::Replay {
            receipt: original,
            print_eligible: true,
        })
    );
    fixture.items[0].job = Some(JobState::Approved);
    assert_eq!(
        fixture.start(0, true, START_REQUEST, 20),
        Ok(StartDecision::Replay {
            receipt: original,
            print_eligible: false,
        })
    );
    assert_eq!(fixture.items[0].job, Some(JobState::Approved));
    assert_eq!(
        fixture.start(0, true, OTHER_START_REQUEST, 21),
        Err(StartRejection::JobAlreadyStarted)
    );
    assert_eq!(fixture.order.first_production_at_ms, Some(10));
}

#[test]
fn replay_returns_the_receipt_after_print_eligibility_has_ended() {
    let mut fixture = Fixture::with_batches();
    let StartDecision::Apply(receipt) = fixture.start(0, true, START_REQUEST, 10).unwrap() else {
        panic!("first start must apply");
    };
    let expected = Ok(StartDecision::Replay {
        receipt,
        print_eligible: false,
    });

    fixture.items[0].job = Some(JobState::Cancelled);
    assert_eq!(fixture.start(0, true, START_REQUEST, 11), expected);
    fixture.items[0].job = Some(JobState::InProduction);
    fixture.items[0].batch = Some(Batch::Revoked);
    assert_eq!(fixture.start(0, true, START_REQUEST, 12), expected);
    fixture.items[0].batch = Some(Batch::Inactive);
    fixture.order.state = OrderState::Completed;
    assert_eq!(fixture.start(0, true, START_REQUEST, 13), expected);
    assert_eq!(
        fixture.start(0, true, OTHER_START_REQUEST, 14),
        Err(StartRejection::JobUnavailable)
    );
}

#[test]
fn missing_start_id_and_historic_start_without_receipt_are_rejected() {
    let mut fixture = Fixture::with_batches();
    assert_eq!(
        fixture.start(0, true, "", 10),
        Err(StartRejection::MissingOperationId)
    );
    fixture.items[0].start = JobStart::Historical(None);
    assert_eq!(
        fixture.start(0, true, START_REQUEST, 10),
        Err(StartRejection::JobAlreadyStarted)
    );
    assert_eq!(
        fixture.cancel(),
        Err(CancellationRejection::ProductionStarted)
    );
}

#[test]
fn subsequent_start_recovers_missing_cutoff_from_an_earlier_job() {
    let mut fixture = Fixture::with_batches();
    fixture.items[0].job = Some(JobState::QualityCheck);
    fixture.items[1].job = Some(JobState::Approved);

    assert_eq!(
        fixture.start(1, true, OTHER_START_REQUEST, 20),
        Err(StartRejection::MissingProductionCutoff)
    );
    assert_eq!(fixture.order.first_production_at_ms, None);
    assert_eq!(fixture.items[1].job, Some(JobState::Approved));

    fixture.items[0].start = JobStart::Historical(Some(10));
    assert_eq!(
        fixture.start(1, true, OTHER_START_REQUEST, 20),
        Ok(StartDecision::Apply(StartReceipt {
            operation_id: OTHER_START_REQUEST,
            job_started_at_ms: 20,
            first_production_at_ms: 10,
        }))
    );
    assert_eq!(fixture.order.first_production_at_ms, Some(10));
    assert_eq!(
        fixture.cancel(),
        Err(CancellationRejection::ProductionStarted)
    );
}

#[test]
fn already_closed_order_or_unavailable_batch_cannot_authorize_more_work() {
    let mut fixture = Fixture::with_batches();
    fixture.items[0].batch = Some(Batch::Revoked);
    assert_eq!(
        fixture.start(0, true, START_REQUEST, 10),
        Err(StartRejection::JobUnavailable)
    );
    fixture.order.state = OrderState::Cancelled(None);
    assert_eq!(fixture.cancel(), Err(CancellationRejection::OrderClosed));
    assert!(fixture.refunds.is_empty());
}

#[test]
fn uat026_concurrent_cancellation_and_start_apply_exactly_one_transition() {
    let fixture = Mutex::new(Fixture::with_batches());
    let gate = Barrier::new(2);
    let (cancelled, started) = thread::scope(|scope| {
        let cancellation = scope.spawn(|| {
            gate.wait();
            fixture.lock().unwrap().cancel()
        });
        let start = scope.spawn(|| {
            gate.wait();
            fixture.lock().unwrap().start(0, true, START_REQUEST, 10)
        });
        (cancellation.join().unwrap(), start.join().unwrap())
    });
    let fixture = fixture.into_inner().unwrap();
    match (cancelled, started) {
        (Ok(CancellationDecision::Apply(_)), Err(StartRejection::JobUnavailable)) => {
            assert_eq!(fixture.order.first_production_at_ms, None);
            assert_eq!(fixture.refunds.len(), 1);
        }
        (Err(CancellationRejection::ProductionStarted), Ok(StartDecision::Apply(_))) => {
            assert_eq!(fixture.order.first_production_at_ms, Some(10));
            assert!(fixture.refunds.is_empty());
        }
        other => panic!("unexpected results: {other:?}"),
    }
}

#[test]
fn uat027_late_worker_does_not_build_anything_for_a_cancelled_order() {
    let mut fixture = Fixture::confirmed();
    let _ = fixture.cancel().unwrap();
    // Exercise the cancelled order guard even with stale item status.
    fixture.items[0].cancelled = false;
    fixture.order_confirmed_event();
    fixture.order_confirmed_event();
    for item in &fixture.items {
        assert_eq!(item.units, 0);
        assert_eq!(item.job, None);
        assert_eq!(item.batch, None);
    }
}

#[test]
fn uat027_worker_skips_an_already_cancelled_item_and_only_prepares_live_item_once() {
    let mut fixture = Fixture::confirmed();
    // Seed the item status directly; this fixture exercises only the worker guard.
    fixture.items[0].cancelled = true;
    fixture.order_confirmed_event();
    fixture.order_confirmed_event();
    assert_eq!(fixture.items[0].units, 0);
    assert_eq!(fixture.items[0].batch, None);
    assert_eq!(fixture.items[0].job, None);
    assert_eq!(fixture.items[1].units, 30);
    assert_eq!(fixture.items[1].batch, Some(Batch::Generated));
    assert_eq!(fixture.items[1].job, Some(JobState::WaitingForApproval));
}
