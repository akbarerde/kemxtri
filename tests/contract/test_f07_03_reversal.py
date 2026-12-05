"""Synthetic contract probe, independent of Team and the F07-02 transaction."""

import sqlite3
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
from threading import Barrier


SCHEMA = """
CREATE TABLE entitlement (
    id TEXT PRIMARY KEY, organizer TEXT, activity TEXT, ticket TEXT, benefit TEXT,
    usage_limit INTEGER, starts INTEGER, ends INTEGER
);
CREATE TABLE usage (
    id TEXT PRIMARY KEY, entitlement TEXT NOT NULL REFERENCES entitlement,
    point TEXT NOT NULL, actor TEXT NOT NULL, used_at INTEGER NOT NULL,
    units INTEGER NOT NULL CHECK (units > 0)
);
CREATE TABLE reversal (
    id INTEGER PRIMARY KEY, origin TEXT NOT NULL UNIQUE REFERENCES usage,
    actor TEXT NOT NULL, reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    reversed_at INTEGER NOT NULL
);
CREATE TABLE reversal_request (
    organizer TEXT, actor TEXT, operation TEXT, activity TEXT, point TEXT, origin TEXT,
    reason TEXT, outcome TEXT, receipt INTEGER REFERENCES reversal, units INTEGER,
    PRIMARY KEY (organizer, actor, operation)
);
CREATE TABLE gate (ticket TEXT PRIMARY KEY, status TEXT NOT NULL);
INSERT INTO entitlement VALUES
    ('ent-A', 'org-A', 'activity-A', 'ticket-A', 'drink', 1, 100, 200),
    ('ent-B', 'org-A', 'activity-B', 'ticket-B', 'drink', 1, 100, 200),
    ('ent-C', 'org-B', 'activity-A', 'ticket-C', 'drink', 1, 100, 200),
    ('ent-D', 'org-A', 'activity-A', 'ticket-D', 'meal', 3, 100, 200);
INSERT INTO usage VALUES
    ('use-A', 'ent-A', 'point-1', 'cashier', 120, 1),
    ('use-B', 'ent-B', 'point-1', 'cashier', 120, 1),
    ('use-C', 'ent-C', 'point-1', 'cashier', 120, 1),
    ('use-D', 'ent-D', 'point-1', 'cashier', 120, 2),
    ('use-E', 'ent-D', 'point-2', 'cashier', 130, 1);
INSERT INTO gate VALUES ('ticket-A', 'checked_in');
"""

ORIGIN_SCOPE = ("org-A", "activity-A", "point-1")
OTHER_POINT = ("org-A", "activity-A", "point-2")
OTHER_ACTIVITY = ("org-A", "activity-B", "point-1")
OTHER_ORGANIZER = ("org-B", "activity-A", "point-1")


def remaining(db, entitlement):
    return db.execute("""
        SELECT e.usage_limit - COALESCE(SUM(u.units), 0)
        FROM entitlement e
        LEFT JOIN usage u ON u.entitlement = e.id
            AND NOT EXISTS (SELECT 1 FROM reversal r WHERE r.origin = u.id)
        WHERE e.id = ? GROUP BY e.id
    """, (entitlement,)).fetchone()[0]


class ReversalTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.path = Path(scratch.name) / "synthetic.sqlite"
        self.reverse_grants = {("supervisor", ORIGIN_SCOPE), ("supervisor", OTHER_POINT),
                               ("supervisor", OTHER_ACTIVITY), ("second-supervisor", ORIGIN_SCOPE),
                               ("other-supervisor", OTHER_ORGANIZER)}
        self.audit_grants = {("auditor", ORIGIN_SCOPE), ("auditor", OTHER_POINT),
                             ("auditor", OTHER_ACTIVITY), ("other-auditor", OTHER_ORGANIZER)}
        with closing(self.connect()) as db:
            db.executescript(SCHEMA)

    def connect(self):
        db = sqlite3.connect(self.path, timeout=5)
        db.execute("PRAGMA foreign_keys = ON")
        return db

    def query(self, statement, params=()):
        with closing(self.connect()) as db, db:
            return db.execute(statement, params).fetchall()

    def reverse(self, operation="undo-1", *, actor="supervisor", scope=ORIGIN_SCOPE,
                origin="use-A", reason="Benefit belum diberikan", now=150):
        if (actor, scope) not in self.reverse_grants:
            return "forbidden", None, 0
        reason = reason.strip()
        if not reason:
            return "reason_required", None, 0
        organizer, activity, point = scope
        key = (organizer, actor, operation)
        fingerprint = (activity, point, origin, reason)
        with closing(self.connect()) as db, db:
            db.execute("BEGIN IMMEDIATE")
            source = db.execute("""
                SELECT u.units FROM usage u JOIN entitlement e ON e.id = u.entitlement
                WHERE u.id = ? AND e.organizer = ? AND e.activity = ? AND u.point = ?
            """, (origin, *scope)).fetchone()
            if source is None:
                return "usage_not_found", None, 0
            previous = db.execute("""
                SELECT activity, point, origin, reason, outcome, receipt, units
                FROM reversal_request WHERE organizer = ? AND actor = ? AND operation = ?
            """, key).fetchone()
            if previous is not None:
                return previous[4:] if previous[:4] == fingerprint else ("operation_conflict", None, 0)

            if db.execute("SELECT 1 FROM reversal WHERE origin = ?", (origin,)).fetchone():
                result = ("already_reversed", None, 0)
            else:
                receipt = db.execute("""
                    INSERT INTO reversal (origin, actor, reason, reversed_at) VALUES (?, ?, ?, ?)
                """, (origin, actor, reason, now)).lastrowid
                result = ("reversed", receipt, source[0])
            db.execute("INSERT INTO reversal_request VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                       (*key, *fingerprint, *result))
            return result

    def audit(self, scope=ORIGIN_SCOPE, actor="auditor"):
        if (actor, scope) not in self.audit_grants:
            return None
        return self.query("""
            SELECT e.ticket, e.benefit, u.id, u.actor, u.used_at, u.units,
                   r.id, r.actor, r.reversed_at, r.reason
            FROM usage u JOIN entitlement e ON e.id = u.entitlement
            LEFT JOIN reversal r ON r.origin = u.id
            WHERE e.organizer = ? AND e.activity = ? AND u.point = ?
            ORDER BY u.used_at, u.id
        """, scope)

    def consume_probe(self, operation, now=150, point="point-2"):
        # This one eligible ticket tests only serialization, the use limit, and expiry.
        with closing(self.connect()) as db, db:
            db.execute("BEGIN IMMEDIATE")
            starts, ends = db.execute("SELECT starts, ends FROM entitlement WHERE id = 'ent-A'").fetchone()
            if not starts <= now < ends:
                return "outside_period"
            if remaining(db, "ent-A") < 1:
                return "exhausted"
            db.execute("INSERT INTO usage VALUES (?, 'ent-A', ?, 'cashier', ?, 1)",
                       (operation, point, now))
            return "redeemed"

    def balance(self, entitlement="ent-A"):
        with closing(self.connect()) as db:
            return remaining(db, entitlement)

    def race(self, *actions):
        start = Barrier(len(actions), timeout=5)

        def run(action):
            start.wait()
            return action()

        with ThreadPoolExecutor(max_workers=len(actions)) as pool:
            return list(pool.map(run, actions))

    def test_effective_permission_is_required_for_each_reverse_and_replay(self):
        for actor in ("cashier", "auditor"):
            self.assertEqual(self.reverse(actor=actor), ("forbidden", None, 0))
        self.assertEqual(self.balance(), 0)
        self.assertEqual(self.query("SELECT * FROM reversal_request"), [])
        self.assertEqual(self.reverse()[0], "reversed")
        self.reverse_grants.remove(("supervisor", ORIGIN_SCOPE))
        self.assertEqual(self.reverse(), ("forbidden", None, 0))
        self.assertEqual(self.reverse(reason="Alasan lain"), ("forbidden", None, 0))
        self.assertEqual(self.balance(), 1)

    def test_origin_must_match_organizer_activity_and_point(self):
        for scope, origin in ((OTHER_POINT, "use-A"), (OTHER_ACTIVITY, "use-A"),
                              (ORIGIN_SCOPE, "use-B"), (ORIGIN_SCOPE, "use-C")):
            with self.subTest(scope=scope, origin=origin):
                self.assertEqual(self.reverse(scope=scope, origin=origin), ("usage_not_found", None, 0))
        self.assertEqual(self.reverse(scope=OTHER_ORGANIZER, origin="use-C")[0], "forbidden")
        self.assertEqual(self.reverse(actor="other-supervisor", scope=OTHER_ORGANIZER),
                         ("usage_not_found", None, 0))
        self.assertEqual(self.query("SELECT * FROM reversal"), [])

    def test_reason_is_required_and_operation_is_bound_to_its_payload(self):
        self.assertEqual(self.reverse(reason=" \t\n"), ("reason_required", None, 0))
        receipt = self.reverse()
        self.assertEqual(receipt, ("reversed", 1, 1))
        self.assertEqual(self.reverse(now=200), receipt)
        for changed in ({"reason": "Alasan lain"}, {"origin": "use-D"},
                        {"origin": "use-E", "scope": OTHER_POINT},
                        {"origin": "use-B", "scope": OTHER_ACTIVITY}):
            with self.subTest(changed=changed):
                self.assertEqual(self.reverse(**changed), ("operation_conflict", None, 0))
        self.assertEqual(self.query("SELECT COUNT(*) FROM reversal_request"), [(1,)])

    def test_restores_only_the_original_units_and_keeps_another_point_usage(self):
        self.assertEqual(self.balance("ent-D"), 0)
        self.assertEqual(self.reverse(origin="use-D"), ("reversed", 1, 2))
        rejected = self.reverse("undo-2", origin="use-D")
        self.assertEqual(rejected, ("already_reversed", None, 0))
        self.assertEqual(self.reverse("undo-2", origin="use-D"), rejected)
        self.assertEqual(self.balance("ent-D"), 2)
        self.assertEqual(self.audit(OTHER_POINT), [
            ("ticket-D", "meal", "use-E", "cashier", 130, 1, None, None, None, None)
        ])

    def test_after_period_only_authorized_roles_correct_and_each_correction_is_audited(self):
        for actor in ("cashier", "auditor"):
            self.assertEqual(self.reverse(actor=actor, now=200), ("forbidden", None, 0))
        self.assertEqual(self.query("SELECT * FROM reversal"), [])
        self.assertEqual(self.reverse(now=200), ("reversed", 1, 1))
        self.reverse_grants.remove(("supervisor", ORIGIN_SCOPE))
        self.assertEqual(self.reverse("undo-2", origin="use-D", now=250), ("forbidden", None, 0))
        self.assertEqual(self.reverse("undo-2", actor="second-supervisor", origin="use-D", now=250,
                                      reason="Salah titik"), ("reversed", 2, 2))
        self.assertEqual(self.audit(), [
            ("ticket-A", "drink", "use-A", "cashier", 120, 1, 1, "supervisor", 200, "Benefit belum diberikan"),
            ("ticket-D", "meal", "use-D", "cashier", 120, 2, 2, "second-supervisor", 250, "Salah titik"),
        ])
        self.assertEqual(self.consume_probe("redeem-2", now=200), "outside_period")
        self.assertEqual(self.balance(), 1)

    def test_audit_shows_both_records_with_scope_and_read_permission(self):
        self.assertEqual(self.reverse(), ("reversed", 1, 1))
        self.assertEqual(self.audit(), [
            ("ticket-A", "drink", "use-A", "cashier", 120, 1, 1, "supervisor", 150, "Benefit belum diberikan"),
            ("ticket-D", "meal", "use-D", "cashier", 120, 2, None, None, None, None),
        ])
        self.assertEqual([row[2] for row in self.audit(OTHER_ACTIVITY)], ["use-B"])
        self.assertEqual([row[2] for row in self.audit(OTHER_ORGANIZER, "other-auditor")], ["use-C"])
        self.assertIsNone(self.audit(OTHER_ORGANIZER))
        self.assertIsNone(self.audit(actor="supervisor"))

    def test_simultaneous_replay_returns_the_same_receipt(self):
        first, second = self.race(self.reverse, self.reverse)
        self.assertEqual(first, second)
        self.assertEqual(first, ("reversed", 1, 1))
        self.assertEqual(self.query("SELECT COUNT(*) FROM reversal_request"), [(1,)])
        self.assertEqual(self.query("SELECT COUNT(*) FROM reversal"), [(1,)])

    def test_simultaneous_new_operations_from_two_actors_reverse_only_once(self):
        results = self.race(self.reverse, lambda: self.reverse("undo-2", actor="second-supervisor"))
        self.assertCountEqual(results, [("reversed", 1, 1), ("already_reversed", None, 0)])
        self.assertEqual(self.balance(), 1)
        self.assertEqual(self.query("SELECT COUNT(*) FROM reversal"), [(1,)])

    def test_reversal_racing_reuse_can_release_only_one_unit_across_points(self):
        result, first, second = self.race(self.reverse, lambda: self.consume_probe("use-F"),
                                       lambda: self.consume_probe("use-G", point="point-1"))
        self.assertEqual(result, ("reversed", 1, 1))
        self.assertIn((first, second), [("redeemed", "exhausted"), ("exhausted", "redeemed"),
                                        ("exhausted", "exhausted")])
        if first == second == "exhausted":
            # Both checked before the reversal committed, so race the restored unit again.
            retry = self.race(lambda: self.consume_probe("use-H"),
                              lambda: self.consume_probe("use-J", point="point-1"))
            self.assertCountEqual(retry, ["redeemed", "exhausted"])
        self.assertEqual(self.balance(), 0)
        self.assertEqual(self.consume_probe("use-I"), "exhausted")
        self.assertEqual(self.reverse(), result)
        self.assertEqual(self.reverse("undo-2"), ("already_reversed", None, 0))
        self.assertEqual(self.query("SELECT COUNT(*) FROM usage WHERE entitlement = 'ent-A'"), [(2,)])
        self.assertEqual(self.query("SELECT * FROM gate"), [("ticket-A", "checked_in")])

    def test_failed_receipt_write_rolls_back_the_reversal(self):
        self.query("""CREATE TRIGGER fail_receipt BEFORE INSERT ON reversal_request
                      BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END""")
        with self.assertRaisesRegex(sqlite3.IntegrityError, "synthetic failure"):
            self.reverse()
        self.assertEqual(self.query("SELECT * FROM reversal"), [])
        self.assertEqual(self.balance(), 0)
        self.query("DROP TRIGGER fail_receipt")
        self.assertEqual(self.reverse(), ("reversed", 1, 1))


if __name__ == "__main__":
    unittest.main()
