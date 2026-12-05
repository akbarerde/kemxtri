"""Run synthetic F05-06 scenarios against an in-memory contract model."""

from collections import Counter
from datetime import time
import json
from pathlib import Path
import unittest


FIXTURE = Path(__file__).with_name("fixtures") / "f05_06_late_ticket_payment.json"
ISSUED = {"issued_from_hold", "reallocated"}
REFUND = {"refund_pending", "refunded"}


class RecoveryModel:
    def __init__(self, order, payment):
        self.order = order
        self.merchant = payment["merchant"]
        self.reference = payment["reference"]
        self.payment = None
        self.status = None
        self.wait_until = None
        self.blocking_reservations = set()
        self.tickets = []
        self.refunds = []
        self.conflicts = set()

    def notice(self, notice, available, claims, origin_holds_group):
        order = self.order
        if (
            notice["merchant"] != self.merchant
            or notice["order"] != order["id"]
            or notice["amount"] != order["ticket_amount"] + order["service_fee"]
            or notice["currency"] != order["currency"]
        ):
            return "reconcile"

        status = notice["status"]
        reference = notice["reference"]
        if status not in ("pending", "failed", "succeeded"):
            return "reconcile"
        if not isinstance(reference, str) or not reference.strip():
            return "reconcile"

        raw_paid_at = notice["paid_at"]
        try:
            paid_at = time.fromisoformat(raw_paid_at) if raw_paid_at is not None else None
            received_at = time.fromisoformat(notice["received_at"])
        except (TypeError, ValueError):
            return "reconcile"
        if received_at.tzinfo is not None or (paid_at is not None and paid_at.tzinfo is not None):
            return "reconcile"
        if status == "succeeded":
            instructions_at = time.fromisoformat(order["payment_instructions_available_at"])
            if paid_at is None or not (instructions_at <= paid_at <= received_at):
                return "reconcile"
        if reference != self.reference:
            return "separate_receipt"
        if status == "pending":
            return self.status or "payment_pending"
        if self.payment is not None:
            if self.payment != (status, paid_at):
                self.conflicts.add(self.reference)
                return "reconcile"
            return self.status

        self.payment = (status, paid_at)
        if status == "failed":
            self.status = "payment_failed"
            return self.status
        return self.allocate(received_at, available, claims, origin_holds_group)

    def allocate(self, now, available, claims, origin_holds_group):
        holders = self.order["holders"]
        relevant_claims = [claims[holder] for holder in holders if holder in claims]
        if any("ticket" in claim for claim in relevant_claims):
            return self.refund()

        reservations = {claim["reservation"] for claim in relevant_claims}
        if (
            self.wait_until is not None
            and now < self.wait_until
            and reservations & self.blocking_reservations
        ):
            return self.status

        if not origin_holds_group and (
            available["activity"] < len(holders)
            or any(
                available[ticket_type] < quantity
                for ticket_type, quantity in Counter(holders.values()).items()
            )
        ):
            return self.refund()

        paid_at = self.payment[1]
        on_time = paid_at <= time.fromisoformat(self.order["expires_at"])
        if relevant_claims:
            deadlines = [time.fromisoformat(claim["held_until"]) for claim in relevant_claims]
            if on_time and self.wait_until is None and all(now < end for end in deadlines):
                self.blocking_reservations = reservations
                self.wait_until = max(deadlines)
                self.status = "waiting"
                return self.status
            return self.refund()

        self.status = "issued_from_hold" if origin_holds_group and on_time else "reallocated"
        self.tickets.extend(
            (f"fixture-ticket-{number}", holder)
            for number, holder in enumerate(holders, 1)
        )
        return self.status

    def recheck(self, now, available, claims, origin_holds_group):
        if self.status == "waiting":
            if self.conflicts:
                return "reconcile"
            return self.allocate(time.fromisoformat(now), available, claims, origin_holds_group)
        return self.status

    def refund(self):
        self.status = "refund_pending"
        amount = self.order["ticket_amount"] + self.order["service_fee"]
        self.refunds.append((f"fixture-refund-{self.reference}", amount))
        return self.status

    def confirm_refund(self, reference):
        if self.status == "refund_pending" and self.refunds[0][0] == reference:
            self.status = "refunded"
        return self.status


class LateTicketPaymentContract(unittest.TestCase):
    def test_synthetic_scenarios(self):
        fixture = json.loads(FIXTURE.read_text(encoding="utf-8"))
        for case in fixture["cases"]:
            with self.subTest(case=case["id"]):
                self.run_case(fixture, case)

    def run_case(self, fixture, case):
        model = RecoveryModel(fixture["order"], fixture["payment"])
        available = fixture["available"].copy()
        claims = {}
        origin_holds_group = False
        for index, step in enumerate(case["steps"], 1):
            with self.subTest(step=index, expected=step["expect"]):
                available.update(step.get("available", {}))
                claims = step.get("claims", claims)
                origin_holds_group = step.get("origin_holds_group", origin_holds_group)
                snapshot = json.dumps([available, claims], sort_keys=True)
                previous = (model.payment, model.status, model.wait_until)
                if "notice" in step:
                    result = model.notice(
                        fixture["payment"] | step["notice"], available, claims, origin_holds_group
                    )
                elif "recheck_at" in step:
                    result = model.recheck(step["recheck_at"], available, claims, origin_holds_group)
                else:
                    result = model.confirm_refund(step["refund_confirmed"])

                self.assertEqual(result, step["expect"])
                self.assertEqual(json.dumps([available, claims], sort_keys=True), snapshot)
                wait_until = model.wait_until.isoformat() if model.wait_until else None
                self.assertEqual(wait_until, step.get("wait_until"))
                if result in {"reconcile", "separate_receipt"}:
                    self.assertEqual((model.payment, model.status, model.wait_until), previous)
                if model.status in ISSUED:
                    self.assertEqual(model.tickets, [
                        ("fixture-ticket-1", "fixture-holder-a"),
                        ("fixture-ticket-2", "fixture-holder-b"),
                    ])
                else:
                    self.assertEqual(model.tickets, [])
                expected_refunds = (
                    [("fixture-refund-fixture-payment-01", 210000)] if model.status in REFUND else []
                )
                self.assertEqual(model.refunds, expected_refunds)
                self.assertEqual(len(model.conflicts), step.get("conflict_count", 0))


if __name__ == "__main__":
    unittest.main()
