import argparse
from datetime import datetime, timedelta, timezone
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from tarfile import DIRTYPE, TarInfo, open as open_tar


JAKARTA = timezone(timedelta(hours=7))
AGES = {"sparse": (29, 30, 31), "dense": tuple(range(1, 15))}


def write_fixture(target, now, ages):
    with target.open("xb") as output, open_tar(fileobj=output, mode="w") as archive:
        for age in ages:
            created = now - timedelta(days=age)
            day = created.date().isoformat()
            dump_name = f"kemxtri-{day}.dump"
            dump = f"F01-10 prune-only fixture {day}\n".encode()
            manifest = json.dumps({
                "createdAtMs": int(created.timestamp() * 1000),
                "dump": dump_name,
                "dumpSha256": sha256(dump).hexdigest(),
                "dumpSize": len(dump),
                "files": [],
            }).encode()
            entries = ((dump_name, dump), (f"files-{day}.json", manifest))
            for name, contents in entries:
                entry = TarInfo(name)
                entry.mtime = int(created.timestamp())
                entry.mode = 0o600
                entry.size = len(contents)
                archive.addfile(entry, BytesIO(contents))
            directory = TarInfo(f"files-{day}")
            directory.mtime = int(created.timestamp())
            directory.mode = 0o700
            directory.type = DIRTYPE
            archive.addfile(directory)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Stage synthetic dated backup sets for pruning tests")
    parser.add_argument("scenario", choices=AGES)
    parser.add_argument("tar", type=Path)
    parser.add_argument("--now", type=datetime.fromisoformat, default=datetime.now(JAKARTA))
    args = parser.parse_args()
    if args.now.utcoffset() is None:
        parser.error("--now must include the time zone offset")
    write_fixture(args.tar, args.now.astimezone(JAKARTA), AGES[args.scenario])
