"""Offline cross-checks for synthetic F05-15 reconciliation evidence."""

from datetime import date, datetime, timedelta, timezone
from decimal import ROUND_HALF_UP, Decimal
from typing import NamedTuple
from unittest import TestCase


WIB = timezone(timedelta(hours=7))


def wib(day, hour, minute=0):
    return datetime(2026, 12, day, hour, minute, tzinfo=WIB)


class Payment(NamedTuple):
    reference: str
    gross: int
    fee: int
    net: int
    succeeded: datetime
    available: datetime


class Transfer(NamedTuple):
    reference: str
    reported_bill: str
    verified_bill: str
    amount: int
    succeeded: datetime
    matched: datetime
    available: datetime


class Payout(NamedTuple):
    reference: str
    amount: int
    processing: datetime
    succeeded: datetime


class Refund(NamedTuple):
    reference: str
    payment: str
    amount: int
    succeeded: datetime


class RefundObligation(NamedTuple):
    payment: str
    provider_paid: datetime
    callback: datetime
    issuance_number: int
    amount: int


GROUP_PAYMENT = Payment("SYN-P-G3", 830_000, 12_000, 818_000, wib(10, 9), wib(11, 10))
GROUP_TICKETS = {"SYN-T41": 500_000, "SYN-T42": 200_000, "SYN-T43": 100_000}
GROUP_PAYOUT = Payout("SYN-X-G3", 240_000, wib(11, 11, 10), wib(11, 11, 20))
GROUP_TRANSFERS = (
    Transfer(
        "SYN-D31", "SYN-BILL-G3", "SYN-BILL-G3", 140_000,
        wib(14, 14, 55), wib(14, 14, 55), wib(14, 15, 10),
    ),
    Transfer(
        "SYN-D32", "SYN-UNKNOWN", "SYN-BILL-G3", 100_000,
        wib(14, 15, 5), wib(15, 9), wib(15, 9, 10),
    ),
)
GROUP_REFUNDS = (
    Refund("SYN-R41", "SYN-P-G3", 500_000, wib(11, 14, 10)),
    Refund("SYN-R42", "SYN-P-G3", 200_000, wib(14, 16)),
    Refund("SYN-R43", "SYN-P-G3", 100_000, wib(15, 10)),
)
GROUP_CANCELLED = wib(11, 14)
REFUND_ALLOCATIONS = {
    "SYN-R41": wib(11, 14),
    "SYN-R42": wib(14, 15, 10),
    "SYN-R43": wib(15, 9, 10),
}
CORE_PAYOUTS = {"SYN-PAYOUT-G3": ("SYN-A", "SYN-X-G3", 240_000)}
CORE_BILLS = {"SYN-BILL-G3": ("SYN-A", 240_000), "SYN-BILL-B": ("SYN-B", 100_000)}


def shares(tickets_after_discount, provider_net):
    organizer = sum(map(Decimal, tickets_after_discount)).quantize(
        Decimal(1), rounding=ROUND_HALF_UP
    )
    return organizer, provider_net - organizer


def funded_tickets(obligations, available):
    funded = []
    ordered = sorted(obligations, key=lambda row: (row.provider_paid, row.issuance_number))
    for obligation in ordered:
        if available < obligation.amount:
            break
        available -= obligation.amount
        funded.append(obligation.issuance_number)
    return funded


class ReconciliationFixtureTests(TestCase):
    def test_single_payment_and_refund_amounts(self):
        for gross, service_fee, net, kemxtri in (
            (210_000, 10_000, 203_500, 3_500),
            (200_000, 0, 193_500, -6_500),
        ):
            with self.subTest(gross=gross):
                ticket_price = 200_000
                self.assertEqual(gross, ticket_price + service_fee)
                self.assertEqual(net, gross - 6_500)
                self.assertEqual(shares([ticket_price], net), (200_000, kemxtri))
                self.assertEqual(gross - ticket_price, service_fee)
                self.assertEqual(ticket_price * Decimal("0.60"), 120_000)

    def test_rounding_compares_separate_and_group_transactions(self):
        separate = shares(["50000.50"], 51_000)
        self.assertEqual(tuple(part * 2 for part in separate), (100_002, 1_998))
        self.assertEqual(shares(["50000.50", "50000.50"], 102_000), (100_001, 1_999))
        self.assertEqual(shares(["50000.49"], 51_000), (50_000, 1_000))

    def test_group_report_reconciles_provider_and_activity_books(self):
        payment = GROUP_PAYMENT
        organizer, kemxtri = shares(GROUP_TICKETS.values(), payment.net)
        self.assertEqual(payment.gross, sum(GROUP_TICKETS.values()) + 30_000)
        self.assertEqual(payment.net, payment.gross - payment.fee)
        self.assertEqual((organizer, kemxtri), (800_000, 18_000))
        self.assertLess(payment.succeeded, payment.available)

        activity, provider_ref, requested = CORE_PAYOUTS["SYN-PAYOUT-G3"]
        payout = GROUP_PAYOUT
        self.assertEqual((activity, provider_ref, requested), ("SYN-A", payout.reference, payout.amount))
        self.assertLess(payment.available, payout.processing)
        self.assertLess(payout.processing, payout.succeeded)

        # Columns: provider cash, organizer free, payout in flight, payout succeeded,
        # funded refund in flight, cash held for approved refunds still waiting for funding.
        for cutoff, expected in (
            (wib(10, 23, 59), (0, 0, 0, 0, 0, 0)),
            (wib(11, 11, 15), (818_000, 560_000, 240_000, 0, 0, 0)),
            (wib(11, 11, 20), (578_000, 560_000, 0, 240_000, 0, 0)),
            (wib(11, 14, 5), (578_000, 0, 0, 240_000, 500_000, 60_000)),
            (wib(14, 15), (78_000, 0, 0, 240_000, 0, 60_000)),
            (wib(14, 15, 10), (218_000, 0, 0, 240_000, 200_000, 0)),
            (wib(15, 23, 59), (18_000, 0, 0, 240_000, 0, 0)),
        ):
            with self.subTest(cutoff=cutoff):
                deposits = sum(
                    row.amount
                    for row in GROUP_TRANSFERS
                    if CORE_BILLS[row.verified_bill][0] == activity
                    and max(row.matched, row.available) <= cutoff
                )
                refunds = sum(row.amount for row in GROUP_REFUNDS if row.succeeded <= cutoff)
                inflight = payout.amount if payout.processing <= cutoff < payout.succeeded else 0
                paid_out = payout.amount if payout.succeeded <= cutoff else 0
                settled_sales = payment.net if payment.available <= cutoff else 0
                settled_share = organizer if payment.available <= cutoff else 0
                refund_allocated = sum(
                    row.amount for row in GROUP_REFUNDS
                    if REFUND_ALLOCATIONS[row.reference] <= cutoff < row.succeeded
                )
                refund_waiting = sum(
                    row.amount for row in GROUP_REFUNDS
                    if GROUP_CANCELLED <= cutoff < REFUND_ALLOCATIONS[row.reference]
                )
                provider_cash = settled_sales + deposits - paid_out - refunds
                unallocated = settled_share + deposits - paid_out - refunds - inflight - refund_allocated
                held_for_refunds = min(unallocated, refund_waiting)
                organizer_free = unallocated - held_for_refunds
                self.assertEqual(
                    (provider_cash, organizer_free, inflight, paid_out, refund_allocated, held_for_refunds),
                    expected,
                )
                settled_kemxtri = kemxtri if payment.available <= cutoff else 0
                self.assertEqual(
                    provider_cash,
                    organizer_free + inflight + refund_allocated + held_for_refunds + settled_kemxtri,
                )

    def test_group_refunds_match_ticket_and_original_payment_on_separate_days(self):
        core_refunds = {"SYN-T41": "SYN-R41", "SYN-T42": "SYN-R42", "SYN-T43": "SYN-R43"}
        provider_refunds = {row.reference: row for row in GROUP_REFUNDS}
        self.assertEqual(len(provider_refunds), len(GROUP_TICKETS))
        self.assertEqual(set(core_refunds.values()), set(provider_refunds))
        self.assertEqual(set(REFUND_ALLOCATIONS), set(provider_refunds))
        for ticket, reference in core_refunds.items():
            row = provider_refunds[reference]
            self.assertEqual(row.payment, GROUP_PAYMENT.reference)
            self.assertEqual(row.amount, GROUP_TICKETS[ticket])
        self.assertEqual(
            [row.succeeded.date() for row in GROUP_REFUNDS],
            [date(2026, 12, 11), date(2026, 12, 14), date(2026, 12, 15)],
        )

    def test_deposit_match_time_and_available_time_reconcile_separately(self):
        notified, deadline = wib(11, 15), wib(14, 15)
        self.assertEqual((notified.weekday(), deadline.weekday()), (4, 0))
        self.assertEqual(notified.time(), deadline.time())

        # The first transfer is seen in both the callback and the daily report.
        reports = (*GROUP_TRANSFERS, GROUP_TRANSFERS[0])
        transfers = {row.reference: row for row in reports}
        self.assertEqual(set(transfers), {"SYN-D31", "SYN-D32"})
        self.assertEqual(transfers["SYN-D31"].reported_bill, "SYN-BILL-G3")
        self.assertNotIn(transfers["SYN-D32"].reported_bill, CORE_BILLS)
        self.assertEqual(
            {
                ref: (row.verified_bill, *CORE_BILLS[row.verified_bill])
                for ref, row in transfers.items()
            },
            {
                "SYN-D31": ("SYN-BILL-G3", "SYN-A", 240_000),
                "SYN-D32": ("SYN-BILL-G3", "SYN-A", 240_000),
            },
        )
        bill_amount = CORE_BILLS["SYN-BILL-G3"][1]
        self.assertEqual(
            sum(row.amount for row in transfers.values() if row.succeeded <= deadline), 140_000
        )
        for as_of, outstanding, available in (
            (deadline, 100_000, 0),
            (wib(14, 15, 7), 100_000, 0),
            (wib(14, 15, 10), 100_000, 140_000),
            (wib(15, 9), 0, 140_000),
            (wib(15, 9, 10), 0, 240_000),
        ):
            with self.subTest(as_of=as_of):
                matched_by_bill = {ref: 0 for ref in CORE_BILLS}
                for row in transfers.values():
                    if row.matched <= as_of:
                        matched_by_bill[row.verified_bill] += row.amount
                settled = sum(
                    row.amount
                    for row in transfers.values()
                    if row.verified_bill == "SYN-BILL-G3"
                    and max(row.matched, row.available) <= as_of
                )
                self.assertEqual(
                    (bill_amount - matched_by_bill["SYN-BILL-G3"], settled),
                    (outstanding, available),
                )
                self.assertEqual(CORE_BILLS["SYN-BILL-B"][1] - matched_by_bill["SYN-BILL-B"], 100_000)

    def test_refund_queue_uses_provider_payment_time_even_when_callback_arrives_last(self):
        obligations = (
            RefundObligation("SYN-Q2", wib(11, 9, 5), wib(11, 9, 6), 12, 250_000),
            RefundObligation("SYN-Q3", wib(11, 9, 10), wib(11, 9, 11), 13, 250_000),
            RefundObligation("SYN-Q1", wib(11, 9), wib(11, 9, 20), 14, 500_000),
        )
        self.assertEqual(len({row.payment for row in obligations}), 3)
        self.assertEqual(max(obligations, key=lambda row: row.callback).issuance_number, 14)
        self.assertEqual(funded_tickets(obligations, 500_000), [14])

    def test_refund_queue_tie_waits_for_head_to_be_funded_in_full(self):
        obligations = (
            RefundObligation("SYN-Q4", wib(11, 9), wib(11, 9, 1), 42, 200_000),
            RefundObligation("SYN-Q4", wib(11, 9), wib(11, 9, 1), 41, 500_000),
        )
        self.assertEqual(funded_tickets(obligations, 300_000), [])
        self.assertEqual(funded_tickets(obligations, 500_000), [41])
        self.assertEqual(funded_tickets(obligations, 700_000), [41, 42])

    def test_group_refund_funding_and_buyer_status_at_cutoffs(self):
        balance_after_payout = 560_000
        for index, refund in enumerate(GROUP_REFUNDS):
            funded = REFUND_ALLOCATIONS[refund.reference]
            previously_funded = sum(row.amount for row in GROUP_REFUNDS[:index])
            settled = sum(
                row.amount for row in GROUP_TRANSFERS if max(row.matched, row.available) <= funded
            )
            available = balance_after_payout + settled - previously_funded
            self.assertGreaterEqual(available, refund.amount)
            self.assertLessEqual(GROUP_CANCELLED, funded)
            self.assertLess(funded, refund.succeeded)
            if index > 0:
                before_funding = sum(
                    row.amount
                    for row in GROUP_TRANSFERS
                    if max(row.matched, row.available) < funded
                )
                self.assertLess(
                    balance_after_payout + before_funding - previously_funded, refund.amount
                )

        for observed, funded_count, refunded_count in (
            (wib(11, 14), 1, 0),
            (wib(14, 15), 1, 1),
            (wib(14, 15, 10), 2, 1),
            (wib(15, 9, 10), 3, 2),
            (wib(15, 10), 3, 3),
        ):
            with self.subTest(observed=observed):
                self.assertEqual(
                    sum(funded <= observed for funded in REFUND_ALLOCATIONS.values()),
                    funded_count,
                )
                self.assertEqual(
                    sum(row.succeeded <= observed for row in GROUP_REFUNDS), refunded_count
                )

    def test_pre_completion_payout_and_review_arithmetic(self):
        cap = 800_000 * 30 // 100
        self.assertEqual(cap, 240_000)
        self.assertLess(cap, 2 * 200_000)
        self.assertEqual(cap - 200_000, 40_000)
        self.assertEqual(min(cap - 200_000, 30_000), 30_000)
        self.assertEqual(800_000 - 240_000, 560_000)
        self.assertEqual(800_000 - 300_000, 500_000)

    def test_late_payment_amount_and_distinct_surplus_reference(self):
        payment = Payment(
            "SYN-P-L2", 210_000, 6_500, 203_500, wib(11, 14, 14), wib(14, 9)
        )
        surplus = payment._replace(reference="SYN-P-L2-SURPLUS")
        deadline, callback = wib(11, 14, 15), wib(11, 14, 20)
        self.assertLess(payment.succeeded, deadline)
        self.assertLess(deadline, callback)
        self.assertEqual(len({row.reference for row in (payment, payment, surplus)}), 2)
        self.assertEqual(payment.gross, 2 * 100_000 + 10_000)
