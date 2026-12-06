use std::sync::{Barrier, Mutex};
use std::thread;

use kemxtri_organizer_core::wristband_cancellation::{
    AddressSnapshotId, CancellationError, PaidItem, PaidOrder, PaidPayment, PaymentId,
    ShipmentLine, ShippingQuote, ShippingRoute, WristbandItemId,
};

struct Fixture {
    payment: PaidPayment,
    items: Vec<PaidItem>,
    regular: WristbandItemId,
    vip: WristbandItemId,
}

impl Fixture {
    fn new() -> Self {
        let regular = WristbandItemId::new();
        let vip = WristbandItemId::new();
        Self {
            payment: PaidPayment {
                id: PaymentId::new(),
                total_rp: 1_050_000,
                shipping_rp: 50_000,
                shipping_refund_allocated_rp: 0,
                route: ShippingRoute {
                    address_snapshot_id: AddressSnapshotId::new(),
                    courier: "fixture-courier".into(),
                    service: "fixture-regular".into(),
                },
            },
            items: vec![
                item(regular, 200, 400, 400_000),
                item(vip, 300, 600, 600_000),
            ],
            regular,
            vip,
        }
    }

    fn order(&self) -> PaidOrder {
        PaidOrder::new(self.payment.clone(), self.items.clone()).unwrap()
    }
}

fn item(item_id: WristbandItemId, quantity: u32, weight_grams: u64, paid_rp: u64) -> PaidItem {
    PaidItem {
        shipment: ShipmentLine {
            item_id,
            quantity,
            weight_grams,
        },
        paid_rp,
        price_refund_allocated_rp: 0,
        production_started: false,
    }
}

fn quote(order: &PaidOrder, item_id: WristbandItemId, amount_rp: u64) -> ShippingQuote {
    ShippingQuote {
        shipment: order.remaining_shipment(item_id, 200).unwrap().unwrap(),
        amount_rp,
    }
}

#[test]
fn cancels_full_regular_line_once_while_vip_is_in_production() {
    let fixture = Fixture::new();
    let (payment_id, regular, vip) = (fixture.payment.id, fixture.regular, fixture.vip);
    let mut order = fixture.order();
    order.start_production(vip).unwrap();

    let quote = quote(&order, regular, 35_000);
    let cancellation = order
        .cancel_item(regular, 200, Some(quote.clone()))
        .unwrap()
        .clone();
    assert_eq!(cancellation.remaining_quote.as_ref(), Some(&quote));
    assert_eq!(cancellation.quantity, 200);
    assert!(!cancellation.order_closed);
    let refund = cancellation.refund.as_ref().unwrap();
    assert_eq!((refund.payment_id, refund.item_id), (payment_id, regular));
    assert_eq!((refund.item_rp, refund.shipping_rp), (400_000, 15_000));
    assert_eq!(refund.total_rp(), 415_000);
    assert_eq!(order.remaining_shipment(regular, 200), Ok(None));
    let retry = order.cancel_item(regular, 200, None).unwrap();
    assert_eq!(retry, &cancellation);
    let remaining = order.fulfillment_items().collect::<Vec<_>>();
    assert_eq!(remaining, vec![item(vip, 300, 600, 600_000).shipment]);
}

#[test]
fn uses_the_original_route_and_actual_remaining_lines_for_shipping() {
    for (new_shipping, expected_refund) in [(35_000, 15_000), (50_000, 0), (55_000, 0)] {
        let fixture = Fixture::new();
        let regular = fixture.regular;
        let route = fixture.payment.route.clone();
        let remaining = fixture.items[1].shipment;
        let mut order = fixture.order();
        let correct = quote(&order, regular, new_shipping);
        assert_eq!(correct.shipment.route, route);
        assert_eq!(correct.shipment.lines, [remaining]);

        let mut wrong_address = correct.clone();
        wrong_address.shipment.route.address_snapshot_id = AddressSnapshotId::new();
        let mut wrong_courier = correct.clone();
        wrong_courier.shipment.route.courier = "other-courier".into();
        let mut wrong_service = correct.clone();
        wrong_service.shipment.route.service = "other-service".into();
        assert_eq!(
            order.cancel_item(regular, 200, None),
            Err(CancellationError::ShippingQuoteMismatch)
        );
        for mismatched in [wrong_address, wrong_courier, wrong_service] {
            assert_eq!(
                order.cancel_item(regular, 200, Some(mismatched)),
                Err(CancellationError::ShippingQuoteMismatch)
            );
        }
        assert_eq!(order.fulfillment_items().count(), 2);
        let cancellation = order.cancel_item(regular, 200, Some(correct)).unwrap();
        assert_eq!(
            cancellation.refund.as_ref().unwrap().shipping_rp,
            expected_refund
        );
    }
}

#[test]
fn accounts_for_previous_allocations_and_returns_the_exact_remaining_payment() {
    let mut fixture = Fixture::new();
    fixture.items[0].price_refund_allocated_rp = 10_000;
    fixture.payment.shipping_refund_allocated_rp = 10_000;
    let (regular, vip) = (fixture.regular, fixture.vip);
    let mut order = fixture.order();

    let quote = quote(&order, regular, 35_000);
    let first = order.cancel_item(regular, 200, Some(quote)).unwrap();
    let refund = first.refund.as_ref().unwrap();
    assert_eq!((refund.item_rp, refund.shipping_rp), (390_000, 5_000));
    let first_refund_rp = refund.total_rp();

    assert_eq!(order.remaining_shipment(vip, 300), Ok(None));
    let last = order.cancel_item(vip, 300, None).unwrap();
    assert!(last.order_closed);
    let refund = last.refund.as_ref().unwrap();
    assert_eq!((refund.item_rp, refund.shipping_rp), (600_000, 35_000));
    assert_eq!(20_000 + first_refund_rp + refund.total_rp(), 1_050_000);
    assert_eq!(order.fulfillment_items().count(), 0);
    assert!(order.cancel_item(vip, 300, None).unwrap().order_closed);
    assert!(!order.cancel_item(regular, 200, None).unwrap().order_closed);
}

#[test]
fn reloading_excludes_cancelled_items_preserves_receipts_and_closes_the_last_item() {
    let mut fixture = Fixture::new();
    fixture.items[0].price_refund_allocated_rp = 10_000;
    fixture.payment.shipping_refund_allocated_rp = 10_000;
    let third = WristbandItemId::new();
    fixture.items.push(item(third, 200, 400, 100_000));
    fixture.payment.total_rp += 100_000;
    let (regular, vip) = (fixture.regular, fixture.vip);
    let mut order = fixture.order();
    let first_quote = quote(&order, regular, 35_000);
    let first = order
        .cancel_item(regular, 200, Some(first_quote))
        .unwrap()
        .clone();
    let second_quote = quote(&order, third, 30_000);
    let second = order
        .cancel_item(third, 200, Some(second_quote))
        .unwrap()
        .clone();
    drop(order);

    fixture.items.reverse();
    let mut reloaded = PaidOrder::restore(
        fixture.payment.clone(),
        fixture.items.clone(),
        vec![first.clone(), second.clone()],
    )
    .unwrap();
    assert_eq!(
        reloaded
            .fulfillment_items()
            .map(|line| line.item_id)
            .collect::<Vec<_>>(),
        [vip]
    );
    assert_eq!(
        reloaded.start_production(regular),
        Err(CancellationError::Cancelled)
    );
    assert_eq!(reloaded.cancel_item(regular, 200, None), Ok(&first));
    assert_eq!(reloaded.cancel_item(third, 200, None), Ok(&second));
    assert_eq!(reloaded.remaining_shipment(vip, 300), Ok(None));
    let last = reloaded.cancel_item(vip, 300, None).unwrap().clone();
    assert!(last.order_closed);
    let last_refund = last.refund.as_ref().unwrap();
    assert_eq!(
        (last_refund.item_rp, last_refund.shipping_rp),
        (600_000, 30_000)
    );
    let allocated_rp = [first.clone(), second.clone(), last.clone()]
        .iter()
        .map(|receipt| receipt.refund.as_ref().unwrap().total_rp())
        .sum::<u64>();
    assert_eq!(20_000 + allocated_rp, fixture.payment.total_rp);

    let mut closed = PaidOrder::restore(
        fixture.payment,
        fixture.items,
        vec![first, second, last.clone()],
    )
    .unwrap();
    assert_eq!(closed.fulfillment_items().count(), 0);
    assert_eq!(closed.cancel_item(vip, 300, None), Ok(&last));
}

#[test]
fn reloading_rejects_duplicate_or_inconsistent_cancellation_history() {
    let fixture = Fixture::new();
    let regular = fixture.regular;
    let mut order = fixture.order();
    let quote = quote(&order, regular, 35_000);
    let saved = order
        .cancel_item(regular, 200, Some(quote))
        .unwrap()
        .clone();
    let mut wrong_payment = saved.clone();
    wrong_payment.refund.as_mut().unwrap().payment_id = PaymentId::new();
    let mut wrong_allocation = saved.clone();
    wrong_allocation.refund.as_mut().unwrap().shipping_rp += 1;
    for history in [
        vec![saved.clone(), saved],
        vec![wrong_payment],
        vec![wrong_allocation],
    ] {
        assert!(matches!(
            PaidOrder::restore(fixture.payment.clone(), fixture.items.clone(), history),
            Err(CancellationError::InvalidSnapshot)
        ));
    }
}

#[test]
fn successive_cancellations_reject_stale_quotes_and_only_allocate_the_new_difference() {
    let mut fixture = Fixture::new();
    let third = WristbandItemId::new();
    fixture.items.push(item(third, 200, 400, 100_000));
    fixture.payment.total_rp += 100_000;
    let (regular, vip) = (fixture.regular, fixture.vip);
    let mut order = fixture.order();
    let stale = quote(&order, third, 35_000);
    let first = quote(&order, regular, 35_000);
    let first = order.cancel_item(regular, 200, Some(first)).unwrap();
    assert_eq!(first.refund.as_ref().unwrap().shipping_rp, 15_000);

    assert_eq!(
        order.cancel_item(third, 200, Some(stale)),
        Err(CancellationError::ShippingQuoteMismatch)
    );
    let second = quote(&order, third, 30_000);
    assert_eq!(second.shipment.lines[0].item_id, vip);
    let second = order.cancel_item(third, 200, Some(second)).unwrap();
    assert_eq!(second.refund.as_ref().unwrap().shipping_rp, 5_000);

    for (item_id, expected) in [(regular, 15_000), (third, 5_000)] {
        let retry = order.cancel_item(item_id, 200, None).unwrap();
        assert_eq!(retry.refund.as_ref().unwrap().shipping_rp, expected);
    }
    let last = order.cancel_item(vip, 300, None).unwrap();
    assert_eq!(last.refund.as_ref().unwrap().shipping_rp, 30_000);
}

#[test]
fn only_the_first_transition_can_succeed_for_the_same_item() {
    for cancel_first in [true, false] {
        let fixture = Fixture::new();
        let (regular, vip) = (fixture.regular, fixture.vip);
        let mut order = fixture.order();
        let quote = quote(&order, regular, 35_000);
        if cancel_first {
            order.cancel_item(regular, 200, Some(quote)).unwrap();
            assert_eq!(
                order.start_production(regular),
                Err(CancellationError::Cancelled)
            );
        } else {
            order.start_production(regular).unwrap();
            assert_eq!(
                order.cancel_item(regular, 200, Some(quote)),
                Err(CancellationError::ProductionStarted)
            );
        }
        assert_eq!(
            order.fulfillment_items().count(),
            if cancel_first { 1 } else { 2 }
        );
        order.start_production(vip).unwrap();
        assert!(order.fulfillment_items().any(|line| line.item_id == vip));
    }
}

#[test]
fn rejects_cancellation_if_a_batch_started_before_the_order_snapshot_was_loaded() {
    let mut fixture = Fixture::new();
    fixture.items[0].production_started = true;
    let regular = fixture.regular;
    let mut order = fixture.order();
    assert_eq!(
        order.remaining_shipment(regular, 200),
        Err(CancellationError::ProductionStarted)
    );
    assert_eq!(
        order.cancel_item(regular, 200, None),
        Err(CancellationError::ProductionStarted)
    );
    assert_eq!(order.fulfillment_items().count(), 2);
}

#[test]
fn concurrent_cancellation_and_print_start_share_the_order_guard() {
    let fixture = Fixture::new();
    let (regular, vip) = (fixture.regular, fixture.vip);
    let order = fixture.order();
    let quote = quote(&order, regular, 35_000);
    let order = Mutex::new(order);
    let together = Barrier::new(2);
    let (print, cancel) = thread::scope(|scope| {
        let print = scope.spawn(|| {
            together.wait();
            order.lock().unwrap().start_production(regular)
        });
        together.wait();
        let cancel = order
            .lock()
            .unwrap()
            .cancel_item(regular, 200, Some(quote))
            .map(|_| ());
        (print.join().unwrap(), cancel)
    });
    assert!(matches!(
        (print, cancel),
        (Ok(()), Err(CancellationError::ProductionStarted))
            | (Err(CancellationError::Cancelled), Ok(()))
    ));
    assert!(
        order
            .into_inner()
            .unwrap()
            .fulfillment_items()
            .any(|line| line.item_id == vip)
    );
}

#[test]
fn rejects_zero_or_partial_quantity_even_on_retry_and_records_zero_due() {
    let mut fixture = Fixture::new();
    fixture.items[0].price_refund_allocated_rp = fixture.items[0].paid_rp;
    fixture.payment.shipping_refund_allocated_rp = fixture.payment.shipping_rp;
    let regular = fixture.regular;
    let mut order = fixture.order();

    for invalid in [0, 199, 201] {
        assert_eq!(
            order.cancel_item(regular, invalid, None),
            Err(CancellationError::Quantity)
        );
    }
    let quote = quote(&order, regular, 35_000);
    let cancellation = order.cancel_item(regular, 200, Some(quote)).unwrap();
    assert_eq!(cancellation.refund, None);
    for invalid in [0, 199, 201] {
        assert_eq!(
            order.cancel_item(regular, invalid, None),
            Err(CancellationError::Quantity)
        );
    }
    assert_eq!(order.cancel_item(regular, 200, None).unwrap().refund, None);
    assert_eq!(order.fulfillment_items().count(), 1);
}

#[test]
fn rejects_paid_snapshots_with_inconsistent_amounts_or_invalid_line_identity() {
    for invalid in [
        |fixture: &mut Fixture| fixture.items[0].paid_rp = u64::MAX,
        |fixture: &mut Fixture| fixture.payment.total_rp -= 1,
        |fixture: &mut Fixture| fixture.payment.shipping_refund_allocated_rp = 50_001,
        |fixture: &mut Fixture| fixture.items[0].price_refund_allocated_rp = 400_001,
        |fixture: &mut Fixture| fixture.items[0].shipment.item_id = fixture.vip,
        |fixture: &mut Fixture| fixture.items[0].shipment.quantity = 0,
    ] {
        let mut fixture = Fixture::new();
        invalid(&mut fixture);
        assert!(matches!(
            PaidOrder::new(fixture.payment, fixture.items),
            Err(CancellationError::InvalidSnapshot)
        ));
    }
}
