from contextlib import closing
from datetime import datetime, timedelta, timezone
from pathlib import Path
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[4]
SCRIPT = ROOT / "infra/deployment/prod/retain-api-timings.py"
REQUEST = "10100000-0000-4000-8000-000000000101"
RECENT = "10100000-0000-4000-8000-000000000102"
STALE = "10100000-0000-4000-8000-000000000103"
NOW = datetime(2026, 7, 1, 9, tzinfo=timezone(timedelta(hours=7)))


def epoch_ms(moment):
    return int(moment.timestamp() * 1_000)


def event(request, moment):
    return (f"http scope=api request_id={request} status=200 duration_ms=4 "
            f"occurred_at_ms={epoch_ms(moment)}\n").encode()


def invoke(database, now_ms, events=None):
    command = [sys.executable, "-I", str(SCRIPT), str(database), "--now-ms", str(now_ms)]
    if events is not None:
        command.append("--ingest")
    return subprocess.run(command, input=events, capture_output=True, check=True).stdout.strip()


with TemporaryDirectory(prefix="f01-10-log-retention-") as scratch:
    database = Path(scratch) / "events.db"
    original = NOW - timedelta(days=30)
    received = original + timedelta(days=2)
    raw = b"fixture-unstructured-marker\n"
    extended = event(STALE, original).rstrip() + b" token=fixture-extra-field\n"
    assert invoke(database, epoch_ms(received), raw + extended + event(REQUEST, original)) == b"accepted=1 expired=0"
    replay = event(REQUEST, original) + event(REQUEST, original + timedelta(days=1))
    assert invoke(database, epoch_ms(NOW) - 1, replay) == b"accepted=0 expired=0"
    assert invoke(database, epoch_ms(NOW), event(REQUEST, original)) == b"accepted=0 expired=1"
    later = event(STALE, original - timedelta(days=1)) + event(RECENT, original + timedelta(days=1))
    assert invoke(database, epoch_ms(NOW), later) == b"accepted=1 expired=0"
    with closing(sqlite3.connect(database)) as connection:
        assert connection.execute("SELECT * FROM api_timings").fetchall() == [
            (RECENT, 200, 4, epoch_ms(original + timedelta(days=1)))
        ]
    assert raw.strip() not in database.read_bytes()
    assert invoke(database, epoch_ms(NOW + timedelta(days=1))) == b"accepted=0 expired=1"
    assert invoke(database, epoch_ms(NOW + timedelta(days=1))) == b"accepted=0 expired=0"

print("API timing retention: late delivery, days 29/30/31, allowlist and retry verified")
