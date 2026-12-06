"""Synthetic redemption acceptance fixture, runnable without the Core workspace."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from dataclasses import dataclass, replace
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Barrier
import json
import sqlite3
import unittest


SCENARIO = """
CREATE TABLE points (id TEXT PRIMARY KEY, organizer TEXT, activity TEXT);
CREATE TABLE assignments (
    officer TEXT, point TEXT REFERENCES points, PRIMARY KEY (officer, point)
);
CREATE TABLE tickets (id TEXT PRIMARY KEY, activity TEXT, organizer TEXT, status TEXT);
CREATE TABLE venue_access (ticket TEXT PRIMARY KEY REFERENCES tickets, status TEXT);
CREATE TABLE credentials (
    id TEXT PRIMARY KEY, scan_ref TEXT UNIQUE, ticket TEXT REFERENCES tickets,
    activity TEXT, organizer TEXT, status TEXT, batch_active INTEGER, bound INTEGER
);
CREATE TABLE entitlements (
    ticket TEXT REFERENCES tickets, benefit TEXT, starts_at INTEGER, ends_at INTEGER,
    max_uses INTEGER, PRIMARY KEY (ticket, benefit)
);
CREATE TABLE benefit_points (benefit TEXT, point TEXT REFERENCES points);
CREATE TABLE usage (
    id INTEGER PRIMARY KEY, ticket TEXT, benefit TEXT, credential TEXT REFERENCES credentials,
    point TEXT REFERENCES points, officer TEXT, used_at INTEGER,
    FOREIGN KEY (ticket, benefit) REFERENCES entitlements
);
CREATE TABLE operations (
    organizer TEXT, officer TEXT, id TEXT, fingerprint TEXT, outcome TEXT,
    usage_id INTEGER UNIQUE REFERENCES usage, PRIMARY KEY (organizer, officer, id)
);

INSERT INTO points VALUES
    ('bar-a', 'org-a', 'festival'), ('bar-b', 'org-a', 'festival'),
    ('shop', 'org-a', 'festival'), ('bar-other-activity', 'org-a', 'fair'),
    ('bar-other-org', 'org-b', 'festival');
INSERT INTO assignments VALUES
    ('officer-a', 'bar-a'), ('officer-b', 'bar-b'), ('officer-a', 'shop'),
    ('officer-a', 'bar-other-activity'), ('officer-a', 'bar-other-org');
INSERT INTO tickets VALUES ('ticket', 'festival', 'org-a', 'exchanged');
INSERT INTO venue_access VALUES ('ticket', 'checked_in');
INSERT INTO credentials VALUES
    ('original', 'synthetic-original', 'ticket', 'festival', 'org-a', 'active', 1, 1),
    ('spare', 'synthetic-spare', NULL, 'festival', 'org-a', 'active', 1, 0);
INSERT INTO entitlements VALUES ('ticket', 'drink', 100, 200, 1);
INSERT INTO benefit_points VALUES
    ('drink', 'bar-a'), ('drink', 'bar-b'), ('drink', 'bar-other-activity'),
    ('drink', 'bar-other-org');
"""


@dataclass(frozen=True)
class Request:
    operation: str = "op-a"
    activity: str = "festival"
    point: str = "bar-a"
    scan_ref: str = "synthetic-original"
    benefit: str = "drink"


def connect(path):
    db = sqlite3.connect(path, timeout=5)
    db.execute("PRAGMA foreign_keys = ON")
    return db


def redeem(path, organizer, officer, request, now):
    """Exercise a single write transaction with pre-resolved fixture identities."""
    fingerprint = sha256(json.dumps([
        request.activity, request.point, request.scan_ref, request.benefit,
    ]).encode()).hexdigest()
    with closing(connect(path)) as db, db:
        db.execute("BEGIN IMMEDIATE")
        allowed = db.execute("""
            SELECT 1 FROM assignments JOIN points ON points.id = assignments.point
            WHERE officer = ? AND point = ? AND organizer = ? AND activity = ?
        """, (officer, request.point, organizer, request.activity)).fetchone()
        if not allowed:
            return "assignment_denied", None

        key = (organizer, officer, request.operation)
        previous = db.execute("""
            SELECT fingerprint, outcome, usage_id FROM operations
            WHERE organizer = ? AND officer = ? AND id = ?
        """, key).fetchone()
        if previous:
            return previous[1:] if previous[0] == fingerprint else ("operation_conflict", None)

        outcome, usage_id = decide(db, organizer, officer, request, now)
        db.execute("INSERT INTO operations VALUES (?, ?, ?, ?, ?, ?)",
                   (*key, fingerprint, outcome, usage_id))
        return outcome, usage_id


def decide(db, organizer, officer, request, now):
    credential = db.execute("""
        SELECT credentials.id, tickets.id FROM credentials
        JOIN tickets ON tickets.id = credentials.ticket
            AND tickets.organizer = credentials.organizer AND tickets.activity = credentials.activity
        WHERE scan_ref = ? AND credentials.organizer = ? AND credentials.activity = ?
            AND credentials.status = 'active' AND batch_active AND bound AND tickets.status = 'exchanged'
    """, (request.scan_ref, organizer, request.activity)).fetchone()
    if not credential:
        return "credential_invalid", None

    credential_id, ticket = credential
    entitlement = db.execute("""
        SELECT starts_at, ends_at, max_uses FROM entitlements
        JOIN benefit_points ON benefit_points.benefit = entitlements.benefit
        WHERE ticket = ? AND entitlements.benefit = ? AND point = ?
    """, (ticket, request.benefit, request.point)).fetchone()
    if not entitlement:
        return "not_eligible", None
    starts_at, ends_at, max_uses = entitlement
    if not starts_at <= now < ends_at:
        return "outside_period", None

    used, = db.execute("SELECT count(*) FROM usage WHERE ticket = ? AND benefit = ?",
                       (ticket, request.benefit)).fetchone()
    if used >= max_uses:
        return "exhausted", None

    usage = db.execute("""
        INSERT INTO usage (ticket, benefit, credential, point, officer, used_at)
        VALUES (?, ?, ?, ?, ?, ?)
    """, (ticket, request.benefit, credential_id, request.point, officer, now))
    return "redeemed", usage.lastrowid


class RedemptionTest(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / "fixture.sqlite3"
        with closing(connect(self.path)) as db:
            db.executescript(SCENARIO)

    def sql(self, statement):
        with closing(connect(self.path)) as db, db:
            return db.execute(statement).fetchall()

    def submit(self, request=Request(), *, organizer="org-a", officer="officer-a", now=150):
        return redeem(self.path, organizer, officer, request, now)

    def race(self, *attempts):
        ready = Barrier(len(attempts), timeout=5)

        def send(attempt):
            officer, request = attempt
            ready.wait()
            return self.submit(request, officer=officer)

        with ThreadPoolExecutor(max_workers=len(attempts)) as devices:
            return list(devices.map(send, attempts))

    def assert_ledger(self, usage, operations):
        self.assertEqual(self.sql("SELECT count(*) FROM usage"), [(usage,)])
        self.assertEqual(self.sql("SELECT count(*) FROM operations"), [(operations,)])

    def test_assignment_scope_is_checked_before_credential_and_replay(self):
        request = Request()
        self.assertEqual(self.submit(request, officer="officer-b"), ("assignment_denied", None))
        self.assertEqual(self.submit(replace(request, activity="fair")), ("assignment_denied", None))
        self.assertEqual(self.submit(request, organizer="org-b"), ("assignment_denied", None))
        self.assert_ledger(0, 0)
        self.assertEqual(self.submit(request), ("redeemed", 1))
        self.sql("DELETE FROM assignments WHERE officer = 'officer-a' AND point = 'bar-a'")
        self.assertEqual(self.submit(request), ("assignment_denied", None))
        self.assert_ledger(1, 1)

    def test_eligible_point_and_ticket_are_required(self):
        request = Request()
        self.assertEqual(self.submit(replace(request, point="shop")), ("not_eligible", None))
        self.assertEqual(self.submit(replace(request, operation="op-benefit", benefit="food")),
                         ("not_eligible", None))
        self.assertEqual(self.submit(replace(request, operation="op-fair", activity="fair",
                                             point="bar-other-activity")), ("credential_invalid", None))
        self.assert_ledger(0, 3)

    def test_credential_is_scoped_to_organizer_with_same_activity_label(self):
        request = Request(point="bar-other-org")
        self.assertEqual(self.submit(request, organizer="org-b"), ("credential_invalid", None))
        self.assert_ledger(0, 1)
        self.assertEqual(self.submit(), ("redeemed", 1))

    def test_period_boundaries_and_usage_limit(self):
        self.assertEqual(self.submit(Request(operation="early"), now=99), ("outside_period", None))
        self.assertEqual(self.submit(Request(operation="end"), now=200), ("outside_period", None))
        self.assertEqual(self.submit(now=100), ("redeemed", 1))
        self.assertEqual(self.submit(Request(operation="last-second"), now=199), ("exhausted", None))
        self.assert_ledger(1, 4)

    def test_usage_limit_is_shared_across_assigned_points(self):
        self.sql("UPDATE entitlements SET max_uses = 2")
        self.assertEqual(self.submit(), ("redeemed", 1))
        self.assertEqual(self.submit(Request(point="bar-b"), officer="officer-b"), ("redeemed", 2))
        self.assertEqual(self.submit(Request(operation="op-extra")), ("exhausted", None))
        self.assert_ledger(2, 3)

    def test_invalid_access_states_preserve_the_entitlement(self):
        for status in ("blocked", "revoked"):
            self.sql(f"UPDATE credentials SET status = '{status}' WHERE id = 'original'")
            self.assertEqual(self.submit(Request(operation=status)), ("credential_invalid", None))
        self.sql("UPDATE credentials SET status = 'active', batch_active = 0 WHERE id = 'original'")
        self.assertEqual(self.submit(Request(operation="inactive-batch")), ("credential_invalid", None))
        self.sql("UPDATE credentials SET batch_active = 1 WHERE id = 'original'")
        self.assertEqual(self.submit(Request(operation="unbound", scan_ref="synthetic-spare")),
                         ("credential_invalid", None))
        self.assertEqual(self.submit(Request(operation="unknown", scan_ref="synthetic-unknown")),
                         ("credential_invalid", None))
        self.sql("UPDATE tickets SET status = 'cancelled'")
        self.assertEqual(self.submit(Request(operation="cancelled")), ("credential_invalid", None))
        self.assert_ledger(0, 6)

    def test_inactive_binding_is_denied_even_when_it_retains_the_ticket_reference(self):
        self.sql("UPDATE credentials SET ticket = 'ticket' WHERE id = 'spare'")
        self.assertEqual(self.submit(Request(operation="ended-binding", scan_ref="synthetic-spare")),
                         ("credential_invalid", None))
        self.assert_ledger(0, 1)
        self.assertEqual(self.submit(), ("redeemed", 1))

    def test_replays_preserve_success_and_denial_and_reject_changed_payload(self):
        early = Request(operation="early")
        self.assertEqual(self.submit(early, now=99), ("outside_period", None))
        self.assertEqual(self.submit(early), ("outside_period", None))
        self.assertEqual(self.submit(), ("redeemed", 1))
        self.assertEqual(self.submit(now=201), ("redeemed", 1))
        for change in ({"scan_ref": "synthetic-spare"}, {"benefit": "food"}, {"point": "shop"},
                       {"activity": "fair", "point": "bar-other-activity"}):
            self.assertEqual(self.submit(replace(Request(), **change)), ("operation_conflict", None))
        self.assert_ledger(1, 2)

    def test_two_devices_competing_across_points_spend_only_one_use(self):
        outcomes = self.race(("officer-a", Request()), ("officer-b", Request(point="bar-b")))
        self.assertCountEqual(outcomes, [("redeemed", 1), ("exhausted", None)])
        self.assertEqual(self.submit(), outcomes[0])
        self.assertEqual(self.submit(Request(point="bar-b"), officer="officer-b"), outcomes[1])
        self.assert_ledger(1, 2)

    def test_simultaneous_duplicate_returns_one_shared_result(self):
        outcomes = self.race(("officer-a", Request()), ("officer-a", Request()))
        self.assertEqual(outcomes, [("redeemed", 1), ("redeemed", 1)])
        self.assert_ledger(1, 1)

    def test_uat_106_simulated_replacement_keeps_ticket_history(self):
        self.assertEqual(self.submit(), ("redeemed", 1))
        with closing(connect(self.path)) as db, db:
            db.execute("UPDATE credentials SET status = 'revoked', bound = 0 WHERE id = 'original'")
            db.execute("UPDATE credentials SET ticket = 'ticket', bound = 1 WHERE id = 'spare'")
        self.assertEqual(self.submit(Request(operation="scan-old")), ("credential_invalid", None))
        self.assertEqual(self.submit(Request(operation="scan-new", scan_ref="synthetic-spare")),
                         ("exhausted", None))
        self.assertEqual(self.submit(), ("redeemed", 1))
        self.assertEqual(self.sql("SELECT ticket, benefit, credential, point, officer, used_at FROM usage"),
                         [("ticket", "drink", "original", "bar-a", "officer-a", 150)])
        self.assertEqual(self.sql("SELECT status FROM venue_access"), [("checked_in",)])
        self.sql("UPDATE venue_access SET status = 'checked_out'")
        self.assertEqual(self.submit(Request(operation="after-exit", scan_ref="synthetic-spare")),
                         ("exhausted", None))
        self.assertEqual(self.sql("SELECT status FROM venue_access"), [("checked_out",)])
        self.assert_ledger(1, 4)

    def test_failed_operation_record_rolls_back_usage_and_allows_retry(self):
        self.sql("""CREATE TRIGGER fail_operation BEFORE INSERT ON operations
                    BEGIN SELECT RAISE(ABORT, 'synthetic write failure'); END""")
        with self.assertRaisesRegex(sqlite3.IntegrityError, "synthetic write failure"):
            self.submit()
        self.assert_ledger(0, 0)
        self.sql("DROP TRIGGER fail_operation")
        self.assertEqual(self.submit(), ("redeemed", 1))
        self.assert_ledger(1, 1)


if __name__ == "__main__":
    unittest.main()
