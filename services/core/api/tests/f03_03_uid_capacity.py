"""Exercise the F03-03 reservation draft in a disposable PostgreSQL 17 container."""

from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import time
from uuid import UUID


TESTS = Path(__file__).resolve().parent
CORE = TESTS.parents[1]
ROOT = CORE.parents[1]
FIXTURES = TESTS / "fixtures"
EXPIRES = "2099-01-01T00:00:00Z"
ORGANIZER_A = UUID(int=1)
ORGANIZER_B = UUID(int=2)


def docker(*args, **kwargs):
    return subprocess.run(["docker", *args], check=True, text=True, capture_output=True, **kwargs)


def literal(value):
    return "'" + str(value).replace("'", "''") + "'"


def item(identifier, prefix, digits, quantity=1):
    return {"item_id": str(UUID(int=identifier)), "prefix": prefix, "digits": digits, "quantity": quantity}


def checkout(organizer, operation, items, expires=EXPIRES):
    key = f"{literal(organizer)}, {literal(UUID(int=operation))}"
    return f"""
        SELECT wristbands.reserve_uid_capacity({key}, {literal(json.dumps(items))}, {literal(expires)});
        INSERT INTO system.f03_03_fixture_invoices VALUES ({key}) ON CONFLICT DO NOTHING;
    """


class Database:
    def __init__(self, container):
        self.container = container

    def command(self, connection):
        return ["docker", "exec", "-i", "-e", f"PGAPPNAME={connection}", self.container,
                "psql", "-XqAt", "-v", "ON_ERROR_STOP=1", "-U", "postgres"]

    def sql(self, script, *, error=None, connection="f03-fixture"):
        result = subprocess.run(self.command(connection), input=script, encoding="utf-8",
                                capture_output=True, timeout=35)
        if error is not None:
            assert result.returncode and error in result.stderr, (error, result.stderr)
        else:
            assert result.returncode == 0, result.stderr
        return result.stdout.strip()

    def attempt(self, organizer, operation, items, *, expires=EXPIRES, error=None):
        self.sql(f"BEGIN; {checkout(organizer, operation, items, expires)} COMMIT;", error=error)

    def state(self, operation):
        identifier = literal(UUID(int=operation))
        return self.sql(f"""
            SELECT (SELECT count(*) FROM wristbands.uid_capacity_reservations WHERE checkout_id = {identifier}),
                   (SELECT count(*) FROM wristbands.uid_capacity_claims WHERE checkout_id = {identifier}),
                   (SELECT count(*) FROM system.f03_03_fixture_invoices WHERE checkout_id = {identifier});
        """)

    def race(self, winner, loser, winner_item, loser_item):
        first = subprocess.Popen(self.command("f03-race-winner"), stdin=subprocess.PIPE,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8")
        try:
            first.stdin.write(f"SET statement_timeout = '15s'; BEGIN;\n"
                              + checkout(ORGANIZER_A, winner, [winner_item])
                              + "\nSELECT 'holding';\n")
            first.stdin.flush()
            assert next((line.strip() for line in first.stdout if line.strip()), None) == "holding"

            with ThreadPoolExecutor(max_workers=1) as executor:
                second = executor.submit(
                    self.sql,
                    f"SET statement_timeout = '15s'; BEGIN; {checkout(ORGANIZER_B, loser, [loser_item])} COMMIT;",
                    error="Insufficient UID capacity", connection="f03-race-loser",
                )
                try:
                    deadline = time.monotonic() + 10
                    while self.sql("""
                        SELECT EXISTS (
                            SELECT FROM pg_stat_activity AS waiting
                            JOIN pg_stat_activity AS holding ON holding.pid = ANY(pg_blocking_pids(waiting.pid))
                            WHERE waiting.application_name = 'f03-race-loser'
                              AND holding.application_name = 'f03-race-winner'
                        );
                    """) != "t":
                        assert time.monotonic() < deadline and not second.done(), "Missing real lock contention"
                        time.sleep(0.05)
                    _, error = first.communicate("COMMIT;\n", timeout=15)
                    assert first.returncode == 0, error
                    second.result()
                finally:
                    if first.poll() is None:
                        first.communicate("ROLLBACK;\n", timeout=15)
        finally:
            if first.poll() is None:
                first.kill()
                first.communicate()
        assert self.state(winner) == "1|1|1"
        assert self.state(loser) == "0|0|0"


def load(db):
    schema = "\n".join(path.read_text(encoding="utf-8") for path in [
        FIXTURES / "f03_03_legacy_base.sql",
        CORE / "migrations/202612050001_hub_data.sql",
        CORE / "migrations/202612050001_hub_projections.sql",
        FIXTURES / "f03_03_uid_capacity.sql",
    ])
    db.sql(f"BEGIN;\n{schema}\nCOMMIT;")
    db.sql(f"INSERT INTO organizers.organizers VALUES ({literal(ORGANIZER_A)}), ({literal(ORGANIZER_B)});")
    history = ROOT / "services/core/modules/production/tests/fixtures/legacy-studio-codes.tsv"
    inserts = []
    for line in history.read_text(encoding="utf-8").splitlines():
        source, wristband, code = map(literal, line.split("\t"))
        inserts.append(f"""
            INSERT INTO studio.issued_codes (code, wristband_id, project_id, source, status, issued_at_ms)
            SELECT {code}, {wristband}, 'synthetic', 'imported', substring({source} FROM 5), 0
            WHERE left({source}, 4) = 'hub_';
            INSERT INTO wristbands.uid_legacy_print_codes (code)
            SELECT {code} WHERE left({source}, 4) <> 'hub_' ON CONFLICT DO NOTHING;
        """)
    db.sql("\n".join(inserts) + """
        INSERT INTO wristbands.uid_legacy_print_codes VALUES ('A1004X'), ('A10-6');
        INSERT INTO wristbands.uid_legacy_print_codes (code)
        SELECT prefix || lpad(n::text, digits, '0')
        FROM (VALUES ('B', 2, 99), ('C', 2, 99), ('Z', 1, 8), ('N', 1, 9), ('T', 1, 8)) AS spaces(prefix, digits, stop)
        CROSS JOIN LATERAL generate_series(0, stop) AS n
        WHERE (prefix, n) NOT IN (('B', 11), ('C', 0), ('C', 10));
    """)


def verify(db):
    print(f"PostgreSQL {db.sql('SHOW server_version;')}", flush=True)
    load(db)
    fingerprint = "SELECT md5(jsonb_agg(to_jsonb(c) ORDER BY code)::text) FROM wristbands.legacy_issued_codes c;"
    before = db.sql(fingerprint)

    db.attempt(ORGANIZER_A, 101, [item(1, "Z", 1)], error="Legacy UID coverage is unavailable")
    assert db.state(101) == "0|0|0"
    db.sql("INSERT INTO wristbands.uid_legacy_coverage (evidence_ref, registry_generation) VALUES ('synthetic', 0);")
    for invalid in [[], [item(1, "ABCDE", 1)], [item(1, "é", 1)], [item(1, "x\n", 1)],
                    [item(1, "A", 11)], [item(1, "A", 0)], [item(1, "A", 4, 0)],
                    [item(1, "A", 4), item(1, "A1", 3)]]:
        db.attempt(ORGANIZER_A, 102, invalid, error="Invalid UID reservation items")
    assert db.state(102) == "0|0|0"

    history_items = [item(1, "a1", 3, 3), item(2, "q", 10), item(3, None, 4, 8)]
    db.attempt(ORGANIZER_A, 103, history_items)
    db.attempt(ORGANIZER_A, 103, list(reversed(history_items)))
    assert db.state(103) == "1|12|1"
    assert db.sql("""
        SELECT string_agg(code, ',' ORDER BY code) FROM wristbands.uid_capacity_claims
    """) == "0000,0001,0002,0003,0004,0005,0006,0008,A1004,A1005,A1006,Q0000000000"
    db.attempt(ORGANIZER_A, 103, [item(1, "a1", 3)], error="retry differs")

    db.attempt(ORGANIZER_A, 104, [item(1, "C", 2), item(2, "C0", 1)])
    assert db.sql("""
        SELECT string_agg(code, ',' ORDER BY item_id) FROM wristbands.uid_capacity_claims WHERE code LIKE 'C%';
    """) == "C10,C00"

    db.attempt(ORGANIZER_A, 105, [item(1, "FR", 1), item(2, "N", 1)], error="Insufficient UID capacity")
    assert db.state(105) == "0|0|0"
    db.attempt(ORGANIZER_A, 106, [item(1, "FR", 1, 10)])
    assert db.state(106) == "1|10|1"

    db.race(107, 108, item(1, "Z", 1), item(2, "z", 1))
    db.race(109, 110, item(1, "B1", 1), item(2, "B", 2))
    assert db.sql("SELECT code FROM wristbands.uid_capacity_claims WHERE code LIKE 'B%';") == "B11"

    expires = db.sql("SELECT clock_timestamp() + interval '6 seconds';")
    db.attempt(ORGANIZER_A, 111, [item(1, "T", 1)], expires=expires)
    release = f"SELECT wristbands.release_expired_uid_capacity({literal(ORGANIZER_A)}, {literal(UUID(int=111))});"
    assert db.sql(release) == "f"
    deadline = time.monotonic() + 12
    while db.sql(f"SELECT clock_timestamp() >= {literal(expires)}::timestamptz;") != "t":
        assert time.monotonic() < deadline, "Reservation did not reach the deadline"
        time.sleep(0.25)
    db.attempt(ORGANIZER_B, 112, [item(1, "T", 1)], error="Insufficient UID capacity")
    assert db.sql(release) == "t"
    assert db.sql(release) == "f"
    assert db.state(111) == "1|0|1"
    db.attempt(ORGANIZER_A, 111, [item(1, "T", 1)], expires=expires, error="reservation was released")
    db.attempt(ORGANIZER_B, 112, [item(1, "T", 1)])
    assert db.state(112) == "1|1|1"

    db.sql("INSERT INTO audit.target_generations VALUES ('studio.issued_codes', 1);")
    db.attempt(ORGANIZER_B, 113, [item(1, "Y", 1)], error="Legacy UID coverage is unavailable")
    assert db.state(113) == "0|0|0"
    assert db.sql(fingerprint) == before
    print("PASS: coverage gate, exact history, overlap, atomic rollback, two contended checkouts, retry and release")


def main():
    image = "postgres:17"
    print(f"Image {docker('image', 'inspect', image, '--format', '{{.Id}}').stdout.strip()}", flush=True)
    container = docker("run", "--rm", "-d", "--network", "none",
                       "-e", "POSTGRES_HOST_AUTH_METHOD=trust", image).stdout.strip()
    try:
        deadline = time.monotonic() + 45
        while subprocess.run(["docker", "exec", container, "pg_isready", "-q", "-h", "127.0.0.1",
                              "-U", "postgres"], capture_output=True).returncode:
            assert time.monotonic() < deadline, "PostgreSQL did not start"
            time.sleep(0.25)
        verify(Database(container))
    finally:
        docker("rm", "-f", container)


if __name__ == "__main__":
    main()
