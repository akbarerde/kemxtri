use super::*;
use std::{
    sync::{Arc, Barrier, Mutex},
    thread,
};

type Capacity = BTreeMap<&'static str, u32>;

#[derive(Clone, Default)]
struct Ledger {
    payments: BTreeMap<String, VerifiedPayment>,
    demands: BTreeMap<String, (String, Capacity)>,
    capacity: Capacity,
    holds: BTreeMap<String, Capacity>,
    decisions: BTreeMap<String, Decision>,
    refunds: BTreeMap<String, i64>,
    repriced: Vec<i128>,
    rates: Option<Rates>,
}

impl Ledger {
    fn add_payment(&mut self, id: &str, payment: VerifiedPayment, demand: Capacity) {
        self.demands.insert(
            payment.invoice_id.clone(),
            (payment.order_id.clone(), demand),
        );
        self.payments.insert(id.into(), payment);
    }

    fn held(&self, invoice: &str) -> u32 {
        self.holds
            .get(invoice)
            .map_or(0, |spaces| spaces.values().sum())
    }
}

#[derive(Clone)]
struct Store {
    ledger: Arc<Mutex<Ledger>>,
    pending: Option<Ledger>,
    fail_record: bool,
}

impl Store {
    fn tx(&mut self) -> &mut Ledger {
        self.pending.as_mut().unwrap()
    }
}

impl ConfirmationStore for Store {
    type Error = &'static str;

    fn atomically<T>(
        &mut self,
        apply: impl FnOnce(&mut Self) -> Result<T, ConfirmationError<Self::Error>>,
    ) -> Result<T, ConfirmationError<Self::Error>> {
        let ledger = Arc::clone(&self.ledger);
        let mut committed = ledger.lock().unwrap();
        self.pending = Some(committed.clone());
        let result = apply(self);
        let pending = self.pending.take().unwrap();
        if result.is_ok() {
            *committed = pending;
        }
        result
    }

    fn lock_payment(&mut self, id: &str) -> Result<LockedPayment, Self::Error> {
        let ledger = self.tx();
        let payment = ledger.payments.get(id).ok_or("unknown payment")?;
        if let Some(decision) = ledger.decisions.get(id) {
            return Ok(LockedPayment::Decided(decision.clone()));
        }
        if ledger
            .decisions
            .keys()
            .any(|other| ledger.payments[other].order_id == payment.order_id)
        {
            return Ok(LockedPayment::SettledByAnotherPayment);
        }
        Ok(LockedPayment::Pending(payment.clone()))
    }

    fn lock_uid_capacity(&mut self, payment: &VerifiedPayment) -> Result<bool, Self::Error> {
        let ledger = self.tx();
        let (order, required) = &ledger.demands[&payment.invoice_id];
        assert_eq!(order, &payment.order_id);
        assert!(!required.is_empty());
        Ok(required.iter().all(|(space, &quantity)| {
            let held_by_others: u32 = ledger
                .holds
                .iter()
                .filter(|(invoice, _)| ledger.demands[*invoice].0 != payment.order_id)
                .filter_map(|(_, spaces)| spaces.get(space))
                .sum();
            ledger.capacity.get(space).copied().unwrap_or_default() - held_by_others >= quantity
        }))
    }

    fn restore_uids(&mut self, payment: &VerifiedPayment) -> Result<(), Self::Error> {
        assert!(self.lock_uid_capacity(payment)?);
        self.release_order_uids(&payment.order_id)?;
        let ledger = self.tx();
        ledger.holds.insert(
            payment.invoice_id.clone(),
            ledger.demands[&payment.invoice_id].1.clone(),
        );
        Ok(())
    }

    fn release_order_uids(&mut self, order: &str) -> Result<(), Self::Error> {
        let ledger = self.tx();
        ledger
            .holds
            .retain(|invoice, _| ledger.demands[invoice].0 != order);
        Ok(())
    }

    fn rates_at_payment(&mut self, payment: &VerifiedPayment) -> Result<Rates, Self::Error> {
        let ledger = self.tx();
        ledger.repriced.push(payment.paid_at_unix_nanos);
        ledger.rates.clone().ok_or("rates unavailable")
    }

    fn record(&mut self, id: &str, decision: &Decision) -> Result<(), Self::Error> {
        let ledger = self.tx();
        assert!(
            ledger
                .decisions
                .insert(id.into(), decision.clone())
                .is_none()
        );
        let amount = match decision {
            Decision::Close { refund_minor, .. } => Some(*refund_minor),
            Decision::Fulfill { refund, .. } => refund.as_ref().map(|refund| refund.total_minor),
        };
        if let Some(amount) = amount {
            assert!(ledger.refunds.insert(id.into(), amount).is_none());
        }
        if self.fail_record {
            Err("write failed")
        } else {
            Ok(())
        }
    }
}

fn rates(items: &[(&str, i64)], shipping_minor: i64) -> Rates {
    Rates {
        currency: "IDR".into(),
        unit_minor_by_item: items.iter().map(|&(id, unit)| (id.into(), unit)).collect(),
        shipping_minor,
        tax_minor: 0,
    }
}

fn fixture(
    items: &[(&str, u32, i64)],
    shipping: i64,
    qr: &[(&'static str, u32)],
    capacity: &[(&'static str, u32)],
    late: bool,
) -> Store {
    let original_rates = rates(
        &items
            .iter()
            .map(|&(id, _, unit)| (id, unit))
            .collect::<Vec<_>>(),
        shipping,
    );
    let quantities_by_item = items.iter().map(|&(id, qty, _)| (id.into(), qty)).collect();
    let due_at_unix_nanos = 1_700_000_000_000_000_000;
    let paid_at_unix_nanos = due_at_unix_nanos + i128::from(late);
    let paid_minor = original_rates.total(&quantities_by_item).unwrap();
    let payment = VerifiedPayment {
        order_id: "order-a".into(),
        invoice_id: "invoice-a".into(),
        paid_at_unix_nanos,
        paid_minor,
        currency: "IDR".into(),
        due_at_unix_nanos,
        invoice_total_minor: paid_minor,
        quantities_by_item,
        original_rates: original_rates.clone(),
        requires_uid: !qr.is_empty(),
    };
    let mut ledger = Ledger {
        capacity: capacity.iter().copied().collect(),
        rates: Some(original_rates),
        ..Ledger::default()
    };
    ledger.add_payment("payment-a", payment, qr.iter().copied().collect());
    Store {
        ledger: Arc::new(Mutex::new(ledger)),
        pending: None,
        fail_record: false,
    }
}

fn fulfill(rates: Rates, total_minor: i64, refund: Option<RateRefund>) -> Outcome {
    Outcome::Decided(Decision::Fulfill {
        rates,
        total_minor,
        refund,
    })
}

fn close(reason: Closure, refund_minor: i64) -> Outcome {
    Outcome::Decided(Decision::Close {
        reason,
        refund_minor,
    })
}

fn confirm_twice(store: &mut Store, expected: Outcome) {
    assert_eq!(confirm(store, "payment-a"), Ok(expected.clone()));
    assert_eq!(confirm(store, "payment-a"), Ok(expected));
    assert_eq!(store.ledger.lock().unwrap().decisions.len(), 1);
}

#[test]
fn on_time_restores_all_at_original_rates_even_without_a_quote() {
    for new in [
        None,
        Some(rates(&[("regular", 4100)], 60_000)),
        Some(rates(&[("regular", 3900)], 40_000)),
    ] {
        let mut store = fixture(
            &[("regular", 100, 4000)],
            50_000,
            &[("qr", 100)],
            &[("qr", 100)],
            false,
        );
        store.ledger.lock().unwrap().rates = new;
        confirm_twice(
            &mut store,
            fulfill(rates(&[("regular", 4000)], 50_000), 450_000, None),
        );
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), 100);
        assert!(ledger.refunds.is_empty());
        assert!(ledger.repriced.is_empty());
    }
}

#[test]
fn the_original_order_keeps_tax_and_refunds_only_item_and_shipping_reductions() {
    let original = Rates {
        tax_minor: 49_500,
        ..rates(&[("regular", 4000)], 50_000)
    };
    let reduced = rates(&[("regular", 3800)], 40_000);
    let tax_increased = Rates {
        tax_minor: 54_000,
        ..original.clone()
    };
    let tax_decreased = Rates {
        tax_minor: 45_000,
        ..original.clone()
    };
    let item_increased = Rates {
        tax_minor: 55_200,
        ..rates(&[("regular", 4100)], 50_000)
    };
    for (late, new, expected) in [
        (
            false,
            tax_increased.clone(),
            fulfill(original.clone(), 499_500, None),
        ),
        (
            true,
            tax_increased,
            fulfill(original.clone(), 499_500, None),
        ),
        (
            true,
            tax_decreased,
            fulfill(original.clone(), 499_500, None),
        ),
        (
            true,
            Rates {
                tax_minor: 50_400,
                ..reduced.clone()
            },
            fulfill(
                Rates {
                    tax_minor: 49_500,
                    ..reduced
                },
                469_500,
                Some(RateRefund {
                    item_minor: [("regular".into(), 20_000)].into(),
                    shipping_minor: 10_000,
                    total_minor: 30_000,
                }),
            ),
        ),
        (
            true,
            item_increased.clone(),
            close(
                Closure::IncreasedRates {
                    checkout_offer: item_increased,
                },
                499_500,
            ),
        ),
    ] {
        let mut store = fixture(
            &[("regular", 100, 4000)],
            50_000,
            &[("qr", 100)],
            &[("qr", 100)],
            late,
        );
        {
            let mut ledger = store.ledger.lock().unwrap();
            let invoice = ledger.payments.get_mut("payment-a").unwrap();
            invoice.original_rates = original.clone();
            invoice.invoice_total_minor = 499_500;
            invoice.paid_minor = 499_500;
            ledger.rates = Some(new);
        }
        confirm_twice(&mut store, expected);
        assert_eq!(
            store.ledger.lock().unwrap().payments["payment-a"].invoice_total_minor,
            499_500
        );
    }
}

#[test]
fn shortage_on_time_or_late_closes_all_spaces_before_repricing() {
    for (late, unit, shipping) in [
        (false, 4000, 50_000),
        (true, 4000, 50_000),
        (true, 3800, 50_000),
        (true, 4200, 50_000),
        (true, 4000, 40_000),
    ] {
        let mut store = fixture(
            &[("regular", 60, 4000), ("vip", 40, 4000)],
            50_000,
            &[("regular", 60), ("vip", 40)],
            &[("regular", 60), ("vip", 39)],
            late,
        );
        {
            let mut ledger = store.ledger.lock().unwrap();
            ledger
                .holds
                .insert("invoice-a".into(), [("regular", 60)].into());
            ledger.rates = Some(rates(&[("regular", unit), ("vip", unit)], shipping));
        }
        let expected = Ok(close(Closure::InsufficientUidCapacity, 450_000));
        assert_eq!(confirm(&mut store, "payment-a"), expected);
        store.ledger.lock().unwrap().capacity.insert("vip", 40);
        assert_eq!(confirm(&mut store, "payment-a"), expected);
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), 0);
        assert_eq!(ledger.refunds, [("payment-a".into(), 450_000)].into());
        assert!(ledger.repriced.is_empty());
    }
}

#[test]
fn late_unchanged_rates_preserve_live_holds_and_restore_released_ones() {
    for held in [false, true] {
        let mut store = fixture(
            &[("regular", 100, 4000)],
            50_000,
            &[("qr", 100)],
            &[("qr", 100)],
            true,
        );
        if held {
            store
                .ledger
                .lock()
                .unwrap()
                .holds
                .insert("invoice-a".into(), [("qr", 100)].into());
        }
        confirm_twice(
            &mut store,
            fulfill(rates(&[("regular", 4000)], 50_000), 450_000, None),
        );
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), 100);
        assert_eq!(
            ledger.repriced,
            [ledger.payments["payment-a"].paid_at_unix_nanos]
        );
        assert!(ledger.refunds.is_empty());
    }
}

#[test]
fn any_increase_closes_even_when_the_total_is_equal_or_lower() {
    for (regular, vip, shipping, replacement_total) in [
        (2000, 4000, 60_000, 460_000),
        (1700, 4200, 50_000, 430_000),
        (1700, 4000, 60_000, 430_000),
        (2100, 4000, 40_000, 450_000),
    ] {
        let mut store = fixture(
            &[("regular", 100, 2000), ("vip", 50, 4000)],
            50_000,
            &[("qr", 150)],
            &[("qr", 150)],
            true,
        );
        let new = rates(&[("regular", regular), ("vip", vip)], shipping);
        {
            let mut ledger = store.ledger.lock().unwrap();
            assert_eq!(
                new.total(&ledger.payments["payment-a"].quantities_by_item),
                Some(replacement_total)
            );
            ledger.rates = Some(new.clone());
        }
        confirm_twice(
            &mut store,
            close(
                Closure::IncreasedRates {
                    checkout_offer: new,
                },
                450_000,
            ),
        );
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), 0);
        assert_eq!(ledger.refunds, [("payment-a".into(), 450_000)].into());
        assert_eq!(ledger.repriced.len(), 1);
    }
}

#[test]
fn reductions_record_quantity_weighted_item_differences_and_shipping_once() {
    for (new_regular, new_vip, shipping, item_minor, shipping_minor, amount) in [
        (2000, 4000, 40_000, BTreeMap::new(), 10_000, 10_000),
        (
            1800,
            3800,
            50_000,
            [("regular".into(), 20_000), ("vip".into(), 10_000)].into(),
            0,
            30_000,
        ),
        (
            1800,
            4000,
            40_000,
            [("regular".into(), 20_000)].into(),
            10_000,
            30_000,
        ),
    ] {
        let mut store = fixture(
            &[("regular", 100, 2000), ("vip", 50, 4000)],
            50_000,
            &[("regular", 100), ("vip", 50)],
            &[("regular", 100), ("vip", 50)],
            true,
        );
        let new = rates(&[("regular", new_regular), ("vip", new_vip)], shipping);
        store.ledger.lock().unwrap().rates = Some(new.clone());
        let refund = RateRefund {
            item_minor,
            shipping_minor,
            total_minor: amount,
        };
        confirm_twice(&mut store, fulfill(new, 450_000 - amount, Some(refund)));
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), 150);
        assert_eq!(ledger.payments["payment-a"].paid_minor, 450_000);
        assert_eq!(ledger.refunds, [("payment-a".into(), amount)].into());
    }
}

#[test]
fn no_qr_uses_the_same_rate_rules_without_reserving_uids() {
    let old = rates(&[("regular", 2000)], 30_000);
    let raised = rates(&[("regular", 2100)], 20_000);
    let reduced = rates(&[("regular", 2000)], 20_000);
    for (late, new, expected) in [
        (
            false,
            rates(&[("regular", 2000)], 40_000),
            fulfill(old.clone(), 230_000, None),
        ),
        (true, old.clone(), fulfill(old, 230_000, None)),
        (
            true,
            raised.clone(),
            close(
                Closure::IncreasedRates {
                    checkout_offer: raised,
                },
                230_000,
            ),
        ),
        (
            true,
            reduced.clone(),
            fulfill(
                reduced,
                220_000,
                Some(RateRefund {
                    item_minor: BTreeMap::new(),
                    shipping_minor: 10_000,
                    total_minor: 10_000,
                }),
            ),
        ),
    ] {
        let mut store = fixture(&[("regular", 100, 2000)], 30_000, &[], &[], late);
        store.ledger.lock().unwrap().rates = Some(new);
        confirm_twice(&mut store, expected);
        assert!(store.ledger.lock().unwrap().holds.is_empty());
    }
}

#[test]
fn failed_writes_roll_back_reservations_and_refund_together() {
    let mut store = fixture(
        &[("regular", 100, 4000)],
        50_000,
        &[("qr", 100)],
        &[("qr", 100)],
        true,
    );
    store.ledger.lock().unwrap().rates = Some(rates(&[("regular", 4000)], 40_000));
    store.fail_record = true;
    assert_eq!(
        confirm(&mut store, "payment-a"),
        Err(ConfirmationError::Store("write failed"))
    );
    {
        let ledger = store.ledger.lock().unwrap();
        assert!(ledger.holds.is_empty());
        assert!(ledger.decisions.is_empty());
        assert!(ledger.refunds.is_empty());
    }
    store.fail_record = false;
    let refund = RateRefund {
        item_minor: BTreeMap::new(),
        shipping_minor: 10_000,
        total_minor: 10_000,
    };
    confirm_twice(
        &mut store,
        fulfill(rates(&[("regular", 4000)], 40_000), 440_000, Some(refund)),
    );
}

#[test]
fn failed_close_preserves_the_original_hold_until_a_retry_commits() {
    let mut store = fixture(
        &[("regular", 100, 4000)],
        50_000,
        &[("qr", 100)],
        &[("qr", 100)],
        true,
    );
    let raised = rates(&[("regular", 4200)], 50_000);
    {
        let mut ledger = store.ledger.lock().unwrap();
        ledger
            .holds
            .insert("invoice-a".into(), [("qr", 100)].into());
        ledger.rates = Some(raised.clone());
    }
    store.fail_record = true;
    assert_eq!(
        confirm(&mut store, "payment-a"),
        Err(ConfirmationError::Store("write failed"))
    );
    {
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), 100);
        assert!(ledger.refunds.is_empty());
    }
    store.fail_record = false;
    let closed = close(
        Closure::IncreasedRates {
            checkout_offer: raised,
        },
        450_000,
    );
    assert_eq!(confirm(&mut store, "payment-a"), Ok(closed.clone()));
    store.ledger.lock().unwrap().rates = Some(rates(&[("regular", 3900)], 40_000));
    assert_eq!(confirm(&mut store, "payment-a"), Ok(closed));
    let ledger = store.ledger.lock().unwrap();
    assert_eq!(ledger.held("invoice-a"), 0);
    assert_eq!(ledger.refunds, [("payment-a".into(), 450_000)].into());
}

#[test]
fn pricing_failure_or_invalid_invoice_has_no_terminal_side_effect() {
    let mut store = fixture(
        &[("regular", 100, 4000)],
        50_000,
        &[("qr", 100)],
        &[("qr", 100)],
        true,
    );
    store.ledger.lock().unwrap().rates = None;
    assert_eq!(
        confirm(&mut store, "payment-a"),
        Err(ConfirmationError::Store("rates unavailable"))
    );
    for invalid in [
        rates(&[("other-item", 4000)], 50_000),
        rates(&[("regular", i64::MAX)], 50_000),
        rates(&[("regular", -1)], 50_000),
        Rates {
            tax_minor: -1,
            ..rates(&[("regular", 4000)], 50_000)
        },
        Rates {
            currency: "USD".into(),
            ..rates(&[("regular", 4000)], 50_000)
        },
    ] {
        store.ledger.lock().unwrap().rates = Some(invalid);
        assert_eq!(
            confirm(&mut store, "payment-a"),
            Err(ConfirmationError::InvalidRates)
        );
    }
    store
        .ledger
        .lock()
        .unwrap()
        .payments
        .get_mut("payment-a")
        .unwrap()
        .paid_minor -= 1;
    assert_eq!(
        confirm(&mut store, "payment-a"),
        Err(ConfirmationError::InvalidInvoice)
    );
    let ledger = store.ledger.lock().unwrap();
    assert!(ledger.holds.is_empty());
    assert!(ledger.refunds.is_empty());
    assert!(ledger.decisions.is_empty());
}

fn race(store: &Store, ids: [&'static str; 2]) -> Vec<Outcome> {
    let start = Arc::new(Barrier::new(2));
    let workers = ids.map(|id| {
        let mut store = store.clone();
        let start = Arc::clone(&start);
        thread::spawn(move || {
            start.wait();
            confirm(&mut store, id).unwrap()
        })
    });
    workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect()
}

#[test]
fn two_orders_racing_for_last_capacity_can_only_fulfill_one() {
    let store = fixture(
        &[("regular", 100, 4000)],
        50_000,
        &[("qr", 100)],
        &[("qr", 100)],
        true,
    );
    {
        let mut ledger = store.ledger.lock().unwrap();
        let mut payment = ledger.payments["payment-a"].clone();
        payment.order_id = "order-b".into();
        payment.invoice_id = "invoice-b".into();
        ledger.add_payment("payment-b", payment, [("qr", 100)].into());
    }
    let outcomes = race(&store, ["payment-a", "payment-b"]);
    assert!(outcomes.contains(&fulfill(rates(&[("regular", 4000)], 50_000), 450_000, None)));
    assert!(outcomes.contains(&close(Closure::InsufficientUidCapacity, 450_000)));
    let ledger = store.ledger.lock().unwrap();
    assert_eq!(ledger.holds.len(), 1);
    assert_eq!(ledger.held("invoice-a") + ledger.held("invoice-b"), 100);
    assert_eq!(ledger.refunds.len(), 1);
}

#[test]
fn same_payment_race_replays_and_distinct_payment_goes_to_surplus_handling() {
    let mut store = fixture(
        &[("regular", 100, 4000)],
        50_000,
        &[("qr", 100)],
        &[("qr", 100)],
        true,
    );
    {
        let mut ledger = store.ledger.lock().unwrap();
        let payment = ledger.payments["payment-a"].clone();
        ledger.add_payment("payment-b", payment, [("qr", 100)].into());
        ledger.rates = Some(rates(&[("regular", 4000)], 40_000));
    }
    let outcomes = race(&store, ["payment-a", "payment-a"]);
    assert_eq!(outcomes[0], outcomes[1]);
    assert_eq!(
        confirm(&mut store, "payment-b"),
        Ok(Outcome::SettledByAnotherPayment)
    );
    let ledger = store.ledger.lock().unwrap();
    assert_eq!(ledger.held("invoice-a"), 100);
    assert_eq!(ledger.refunds, [("payment-a".into(), 10_000)].into());
    assert_eq!(ledger.repriced.len(), 1);
}

#[test]
fn confirmations_across_invoices_for_the_same_order_settle_it_once() {
    let unchanged = rates(&[("regular", 4000)], 50_000);
    for (capacity, expected, holds, refunds) in [
        (99, close(Closure::InsufficientUidCapacity, 450_000), 0, 1),
        (200, fulfill(unchanged, 450_000, None), 1, 0),
    ] {
        let store = fixture(
            &[("regular", 100, 4000)],
            50_000,
            &[("qr", 100)],
            &[("qr", capacity)],
            true,
        );
        {
            let mut ledger = store.ledger.lock().unwrap();
            let mut payment = ledger.payments["payment-a"].clone();
            payment.invoice_id = "invoice-b".into();
            ledger.add_payment("payment-b", payment, [("qr", 100)].into());
        }
        let outcomes = race(&store, ["payment-a", "payment-b"]);
        assert!(outcomes.contains(&expected));
        assert!(outcomes.contains(&Outcome::SettledByAnotherPayment));
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.decisions.len(), 1);
        assert_eq!(ledger.holds.len(), holds);
        assert_eq!(ledger.refunds.len(), refunds);
    }
}

#[test]
fn sibling_invoice_holds_are_reused_or_released_with_the_order() {
    let original = rates(&[("regular", 4000)], 50_000);
    let raised = rates(&[("regular", 4000)], 60_000);
    for (capacity, changed_rates, expected, paid_invoice_hold) in [
        (100, None, fulfill(original, 450_000, None), 100),
        (
            99,
            None,
            close(Closure::InsufficientUidCapacity, 450_000),
            0,
        ),
        (
            100,
            Some(raised.clone()),
            close(
                Closure::IncreasedRates {
                    checkout_offer: raised,
                },
                450_000,
            ),
            0,
        ),
    ] {
        let mut store = fixture(
            &[("regular", 100, 4000)],
            50_000,
            &[("qr", 100)],
            &[("qr", capacity), ("vip", 10)],
            changed_rates.is_some(),
        );
        {
            let mut ledger = store.ledger.lock().unwrap();
            ledger.demands.insert(
                "sibling".into(),
                ("order-a".into(), [("qr", capacity)].into()),
            );
            ledger
                .holds
                .insert("sibling".into(), [("qr", capacity)].into());
            ledger
                .demands
                .insert("unrelated".into(), ("order-b".into(), [("vip", 10)].into()));
            ledger
                .holds
                .insert("unrelated".into(), [("vip", 10)].into());
            ledger.rates = changed_rates;
        }
        confirm_twice(&mut store, expected);
        let ledger = store.ledger.lock().unwrap();
        assert_eq!(ledger.held("invoice-a"), paid_invoice_hold);
        assert_eq!(ledger.held("sibling"), 0);
        assert_eq!(ledger.held("unrelated"), 10);
    }
}
