import hashlib
import json
import re
import sys
from pathlib import Path


def verify(path, size, digest):
    with path.open("rb") as file:
        if path.stat().st_size != size or hashlib.file_digest(file, "sha256").hexdigest() != digest:
            sys.exit(f"Backup verification failed for {path}")


if len(sys.argv) not in (3, 4) or (len(sys.argv) == 4 and sys.argv[3] != "--bundle-list"):
    sys.exit("Usage: verify-backup.py <source-directory> <date> [--bundle-list]")

root, day = Path(sys.argv[1]), sys.argv[2]
if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", day):
    sys.exit("Set the backup date in YYYY-MM-DD format")
manifest = json.loads((root / f"files-{day}.json").read_bytes())
dump = f"kemxtri-{day}.dump"
if manifest["dump"] != dump:
    sys.exit("The dump and manifest dates differ")

verify(root / dump, manifest["dumpSize"], manifest["dumpSha256"])
bundles = []
for entry in manifest["files"]:
    sha = entry["sha256"]
    if not re.fullmatch("[0-9a-f]{64}", sha):
        sys.exit("Invalid bundle name in manifest")
    name = f"{sha}.kemxtri"
    verify(root / "files" / name, entry["size"], sha)
    bundles.append(name)

if len(sys.argv) == 4:
    for name in bundles:
        print(name)
else:
    print(f"Verified {dump} and {len(bundles)} bundle(s)")
