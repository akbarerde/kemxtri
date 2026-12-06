"""Keep a local copy of Core's allowlisted HTTP timing events for 30 days."""

import argparse
from contextlib import closing
import os
from pathlib import Path
import re
import sqlite3
import sys
import time


RETENTION_MS = 30 * 24 * 60 * 60 * 1_000
API_TIMING = re.compile(
    rb"http scope=api request_id=([0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}) "
    rb"status=([1-5][0-9]{2}) duration_ms=([0-9]{1,15}) occurred_at_ms=([0-9]{1,15})"
)


def maintain(database, events, now_ms):
    cutoff = now_ms - RETENTION_MS
    with closing(sqlite3.connect(database)) as connection, connection:
        connection.execute("PRAGMA secure_delete=ON")
        connection.execute("""
            CREATE TABLE IF NOT EXISTS api_timings (
                request_id TEXT PRIMARY KEY,
                status INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL,
                occurred_at_ms INTEGER NOT NULL
            ) STRICT, WITHOUT ROWID
        """)
        connection.execute("""
            CREATE INDEX IF NOT EXISTS api_timings_by_time ON api_timings (occurred_at_ms)
        """)
        removed = connection.execute(
            "DELETE FROM api_timings WHERE occurred_at_ms <= ?", (cutoff,)
        ).rowcount
        accepted = 0
        for line in events:
            match = API_TIMING.fullmatch(line.rstrip(b"\r\n"))
            if match is None:
                continue
            request_id, status, duration, occurred = match.groups()
            occurred = int(occurred)
            if cutoff < occurred <= now_ms:
                accepted += connection.execute("""
                    INSERT INTO api_timings VALUES (?, ?, ?, ?)
                    ON CONFLICT(request_id) DO NOTHING
                """, (request_id.decode("ascii"), int(status), int(duration), occurred)).rowcount
    return accepted, removed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("database", type=Path)
    parser.add_argument("--ingest", action="store_true", help="read a finite batch from stdin")
    parser.add_argument("--now-ms", type=int, help="override the clock for a synthetic fixture")
    args = parser.parse_args()
    now = args.now_ms if args.now_ms is not None else time.time_ns() // 1_000_000
    if not 0 < now < 10**15:
        parser.error("the reference clock must be a positive Unix time in milliseconds")
    os.umask(0o077)
    accepted, removed = maintain(args.database, sys.stdin.buffer if args.ingest else (), now)
    print(f"accepted={accepted} expired={removed}")
