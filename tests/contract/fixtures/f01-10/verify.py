from contextlib import closing
from datetime import datetime, timedelta
from hashlib import sha256
import json
from pathlib import Path
import re
import sqlite3
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parent
BUNDLE_SHA = "b13ce3a9c23e38bf735cdb263064468be20fcf7e7c9e77e8abf2978764703a5b"
ASSET_SHA = "b68bf79f90db52e7584e8e552ef8cfbad9baf0f42ab57a35ef7c6d65642c7cfd"


def verify_bundle():
    filename = ROOT / "restore.kemxtri"
    assert sha256(filename.read_bytes()).hexdigest() == BUNDLE_SHA
    asset_path = f"assets/{ASSET_SHA}.png"
    with ZipFile(filename) as bundle, closing(sqlite3.connect(":memory:")) as database:
        assert bundle.namelist() == ["project.json", "project.db", asset_path]
        assert bundle.testzip() is None
        assert sha256(bundle.read(asset_path)).hexdigest() == ASSET_SHA
        manifest = json.loads(bundle.read("project.json"))
        assert manifest["app"] == "KEMXTRI Console"
        assert manifest["wristbands"] == 1
        database.deserialize(bundle.read("project.db"))
        assert database.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert database.execute("PRAGMA foreign_key_check").fetchall() == []
        assert dict(database.execute(
            "SELECT module, MAX(version) FROM schema_migrations GROUP BY module"
        )) == manifest["schema"]
        assert database.execute(
            "SELECT id, name FROM projects_projects"
        ).fetchall() == [(manifest["project"]["id"], manifest["project"]["name"])]
        categories = database.execute("SELECT category FROM projects_wristbands").fetchall()
        assert len(categories) == manifest["wristbands"]
        assert all(1 <= len(category.strip()) <= 40 for (category,) in categories)
        assert database.execute(
            "SELECT a.sha256 FROM artwork_artworks a "
            "JOIN projects_wristbands w ON a.wristband_id = w.id WHERE w.project_id = ?",
            (manifest["project"]["id"],),
        ).fetchall() == [(ASSET_SHA,)]
        rows = database.execute("SELECT cells FROM dataset_rows ORDER BY no").fetchall()
        assert [json.loads(cells) for (cells,) in rows] == [
            ["F01-RESTORE-0001", "0001"],
            ["F01-RESTORE-0002", "0002"],
            ["F01-RESTORE-0003", "0003"],
        ]


def verify_pilot():
    pilot = json.loads((ROOT / "pilot.json").read_text(encoding="utf8"))
    organizer_status = {row["id"]: row["status"] for row in pilot["organizers"]}
    assert organizer_status == {"org-a": "approved", "org-b": "underReview"}
    activities = {row["id"]: row for row in pilot["activities"]}
    assert {row["organizer"] for row in activities.values()} == organizer_status.keys()
    draft = activities["activity-b"]
    assert (draft["organizer"], draft["status"], draft["visibility"]) == ("org-b", "DRAFT", "private")
    orders = {row["id"]: row for row in pilot["orders"]}
    for order in orders.values():
        activity = activities[order["activity"]]
        assert organizer_status[activity["organizer"]] == "approved"
        assert (activity["status"], activity["visibility"]) == ("PUBLISHED", "public")
    for ticket in pilot["tickets"]:
        assert orders[ticket["order"]]["activity"] == ticket["activity"]
        assert len(ticket["identityTail"]) <= 4
    for device in pilot["devices"]:
        activity = activities[device["activity"]]
        assert device["point"] in (activity["exchange"], activity["gate"])

    paid, duplicate, older, unknown = pilot["providerEvents"]
    order = orders[paid["reference"]]
    assert paid == duplicate
    assert paid["amountIdr"] == order["amountIdr"]
    assert paid["organizer"] == activities[order["activity"]]["organizer"]
    assert older["reference"] == paid["reference"] and older["state"] == "pending"
    assert unknown["reference"] not in orders

    dates = {name: datetime.fromisoformat(value) for name, value in pilot["retention"].items()}
    assert dates["logReceivedAt"] - dates["logOccurredAt"] == timedelta(days=2)
    assert dates["logExpiresAt"] - dates["logOccurredAt"] == timedelta(days=30)
    assert dates["backupExpiresAt"] - dates["backupCreatedAt"] == timedelta(days=30)


def verify_no_identity_numbers():
    """Fixtures and the evidence document never hold a full identity, tax or account
    number: a 15-16 digit run or an NPWP-formatted number fails the check."""
    long_number = re.compile(r"(?<![\w.])\d{15,16}(?![\w.])")
    npwp = re.compile(r"\d{2}\.\d{3}\.\d{3}\.\d-\d{3}\.\d{3}")
    files = [path for path in ROOT.iterdir() if path.suffix in {".json", ".sql", ".py"}]
    files.append(ROOT.parents[3] / "docs/evidence/F01-10-DATA-CONTROLS.md")
    for path in files:
        text = path.read_text(encoding="utf8")
        assert not long_number.search(text) and not npwp.search(text), path.name
    pilot = json.loads((ROOT / "pilot.json").read_text(encoding="utf8"))
    assert all(len(ticket["identityTail"]) <= 4 for ticket in pilot["tickets"])
    return len(files)


if __name__ == "__main__":
    verify_bundle()
    verify_pilot()
    scanned = verify_no_identity_numbers()
    print(f"Bundle and pilot fixture verified (SQLite {sqlite3.sqlite_version}); "
          f"no full identity number in {scanned} files")
