"""Run a built Core and Worker against one disposable PostgreSQL 17 container."""

import argparse
from contextlib import closing
from datetime import datetime, timedelta, timezone
from hashlib import sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import re
from secrets import token_hex
import shutil
import subprocess
import sys
from tarfile import open as open_tar
from tempfile import TemporaryDirectory
import time


FIXTURE = Path(__file__).resolve().parent
ROOT = FIXTURE.parents[3]
JAKARTA = timezone(timedelta(hours=7))
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
TIMING = re.compile(rb"http scope=api request_id=([0-9a-f-]{36}) status=(\d{3}) duration_ms=\d+ occurred_at_ms=\d+")
PUBLICATION = re.compile(rb"Backup made for (\d{4}-\d{2}-\d{2}) job=backup")


def command(*args, data=None, env=None, check=True):
    result = subprocess.run(args, input=data, env=env, capture_output=True, check=False,
                            timeout=40, creationflags=NO_WINDOW)
    if check and result.returncode:
        raise RuntimeError(f"{Path(args[0]).name} exited {result.returncode}")
    return result


def wait_for(check, label, process=None):
    deadline = time.monotonic() + 30
    while not check():
        if time.monotonic() >= deadline or (process and process.poll() is not None):
            raise RuntimeError(f"{label} did not complete")
        time.sleep(0.2)


def run_service(binary, env, log_path, check, label):
    with log_path.open("wb") as log:
        process = subprocess.Popen([binary], env=env, stdout=log, stderr=log, creationflags=NO_WINDOW)
        try:
            wait_for(lambda: check(log_path.read_bytes()), label, process)
        finally:
            process.terminate()
            process.wait(timeout=10)
    return log_path.read_bytes()


def probes(marker):
    """Success, gate rejection, credential rejection and error paths. Every request
    carries the marker in the query, an extra header, the cookie, the bearer value
    and the JSON body, so a leak into the technical log can be found. The origin
    stays valid on the credential probes so the request reaches the handler."""
    body = json.dumps({"fixture": marker, "email": f"{marker}@example.invalid",
                       "password": marker, "token": marker}).encode()
    site = {"Host": "main.localhost", "Origin": "http://main.localhost"}
    return [
        ("success", "GET", f"/api/health?fixture={marker}", None, {}, (200,)),
        ("rpc-rejected", "POST", f"/api/v1/rpc/whoami?fixture={marker}", body, {}, (401,)),
        ("credentials-rejected", "POST", "/api/auth/sign-in/email", body, site, (401,)),
        ("origin-rejected", "POST", "/api/auth/sign-in/email", body,
         {"Host": "main.localhost", "Origin": f"http://{marker.lower()}.invalid"}, (403,)),
        ("error", "GET", f"/api/fixture-missing-{marker}", None, {}, (404,)),
    ]


def check_api_log(core, scratch, env):
    marker = "F0110-DUMMY-" + token_hex(8)
    # Only the health probe echoes a request ID, so the other probes are matched by
    # the multiset of logged statuses. Nothing else sends requests to this process.
    observed = []
    health_id = None

    def query(log):
        nonlocal health_id
        if not observed:
            address = re.search(rb"KEMXTRI listening on 127\.0\.0\.1:(\d+)", log)
            if address is None:
                return False
            for label, method, path, body, extra, statuses in probes(marker):
                with closing(HTTPConnection("127.0.0.1", int(address.group(1)), timeout=3)) as connection:
                    headers = {"Authorization": f"Bearer {marker}", "Cookie": f"fixture={marker}",
                               "Content-Type": "application/json", "X-Fixture": marker, **extra}
                    connection.request(method, path, body=body, headers=headers)
                    response = connection.getresponse()
                    assert response.status in statuses, (label, response.status)
                    if label == "success":
                        health_id = response.getheader("x-request-id")
                        assert health_id
                    observed.append((label, response.status))
                    response.read()
        return len(TIMING.findall(log)) == len(observed)

    logs = run_service(core, {**env, "HOST": "127.0.0.1", "PORT": "0"},
                       scratch / "api.log", query, "API timing probe")
    leak = re.compile(rb"F0110-DUMMY|f0110-dummy", re.IGNORECASE)
    assert not leak.search(logs)
    assert sorted(label for label, _ in observed) == sorted(
        ["success", "rpc-rejected", "credentials-rejected", "origin-rejected", "error"])
    lines = TIMING.findall(logs)
    assert sorted(int(status) for _, status in lines) == sorted(status for _, status in observed)
    assert any(request_id.decode() == health_id for request_id, _ in lines)
    store = scratch / "timings.db"
    stored = command(sys.executable, "-I", ROOT / "infra/deployment/prod/retain-api-timings.py",
                     store, "--ingest", data=logs)
    assert stored.stdout.strip() == f"accepted={len(observed)} expired=0".encode()
    assert not leak.search(stored.stdout + stored.stderr + store.read_bytes())
    print(f"API timing: {len(observed)} events (health, RPC bearer rejection, credential rejection, "
          "origin-gate rejection, 404) accepted with a timestamp, zero synthetic marker matches in the "
          "log, the ingest output and the stored events")

def check_pending_publication(worker, scratch, env, live, dense_archive, now):
    data = scratch / "pending-publication"
    backups = data / "backups"
    backups.mkdir(parents=True)
    shutil.copytree(live, data / "files" / "bundles")
    prior = (now - timedelta(days=1)).date().isoformat()
    with open_tar(dense_archive) as archive:
        members = [member for member in archive.getmembers() if prior in member.name]
        archive.extractall(backups, members=members, filter="data")
    manifest = backups / f"files-{prior}.json"
    pending = manifest.with_suffix(".json.part")
    manifest.rename(pending)
    staged = backups / ".part-backup-prior-fixture"
    staged.mkdir()
    dump = f"kemxtri-{prior}.dump"
    (backups / dump).rename(staged / dump)
    (backups / f"files-{prior}").rename(staged / "bundles")
    marker = staged / "fixture-unrecognized"
    marker.write_bytes(b"keep intact")
    staged_dump = (staged / dump).read_bytes()
    original_manifest = pending.read_bytes()

    env = {**env, "DATA_DIR": str(data)}
    log = scratch / "pending-publication.log"
    logs = run_service(worker, env, log, PUBLICATION.search, "publication alongside prior staging")
    today = PUBLICATION.search(logs).group(1).decode()
    assert b"Maintenance failed job=backup_expiry" not in logs
    assert marker.read_bytes() == b"keep intact"
    assert pending.read_bytes() == original_manifest and (staged / dump).read_bytes() == staged_dump
    assert (staged / "bundles").is_dir()

    manifest = backups / f"files-{today}.json"
    canonical = backups / f"kemxtri-{today}.dump"
    archive = backups / f"files-{today}"
    manifest_bytes = manifest.read_bytes()
    digest = json.loads(manifest_bytes)["dumpSha256"]
    for phase in ("before-archive", "after-archive"):
        staged = backups / f".part-backup-{phase}-fixture"
        staged.mkdir()
        canonical.rename(staged / canonical.name)
        manifest.rename(staged / manifest.name)
        canonical.write_bytes(b"older unpublished generation")
        if phase == "before-archive":
            archive.rename(staged / "bundles")
            archive.mkdir()
            previous = b"older archived bundle"
            bundle_name = sha256(previous).hexdigest() + ".kemxtri"
            (archive / bundle_name).write_bytes(previous)
        else:
            shutil.copytree(archive, staged / "bundles")

        run_service(worker, env, log, PUBLICATION.search, f"resume pending publication {phase}")
        assert manifest.read_bytes() == manifest_bytes
        assert sha256(canonical.read_bytes()).hexdigest() == digest
        assert not (staged / canonical.name).exists()
        if phase == "before-archive":
            assert (staged / f"files-{today}.displaced" / bundle_name).read_bytes() == previous
        else:
            redundant = staged / f"files-{today}.redundant"
            assert not (staged / "bundles").exists()
            assert sorted(p.name for p in redundant.iterdir()) == sorted(p.name for p in archive.iterdir())

    assert marker.read_bytes() == b"keep intact"
    print("Worker publication: prior-date staging preserved and same-date generation recovered "
          "before and after the archive rename")


def check_locked_dump_retry(worker, scratch, env, live):
    if os.name != "nt":
        return
    data = scratch / "locked-dump"
    backups = data / "backups"
    backups.mkdir(parents=True)
    shutil.copytree(live, data / "files" / "bundles")
    today = datetime.now(JAKARTA).date().isoformat()
    dump = backups / f"kemxtri-{today}.dump"
    dump.write_bytes(b"older unpublished generation")
    env = {**env, "DATA_DIR": str(data)}
    log = scratch / "locked-dump.log"
    manifest = backups / f"files-{today}.json"
    pending = manifest.with_suffix(".json.part")
    with dump.open("rb") as held:
        # This Windows file handle allows reads but denies rename/delete.
        run_service(worker, env, log, lambda rows: b"Maintenance failed job=backup job_id=" in rows,
                    "blocked dump rename")
        manifest_bytes = pending.read_bytes()
        staged_dumps = list(backups.glob(f".part-backup-*/{dump.name}"))
        assert len(staged_dumps) == 1
        digest = json.loads(manifest_bytes)["dumpSha256"]
        owner = backups / f"files-{today}" / f".pending-dump-{digest}"
        assert owner.is_file()
        assert sha256(staged_dumps[0].read_bytes()).hexdigest() == digest
        assert held.read() == b"older unpublished generation"
        assert not manifest.exists()

    run_service(worker, env, log, PUBLICATION.search, "retry after releasing the dump handle")
    assert manifest.read_bytes() == manifest_bytes
    assert sha256(dump.read_bytes()).hexdigest() == digest
    assert not pending.exists() and not staged_dumps[0].exists()
    assert not owner.exists()
    print("Worker publication: Windows rename error preserved the staged dump and retry restored it")


def smoke(scratch, core, worker, pg_dump, postgres):
    password = token_hex(20)
    command("docker", "run", "--pull=never", "--rm", "-d", "--name", postgres,
            "--publish", "127.0.0.1::5432", "--read-only",
            "--tmpfs", "/var/lib/postgresql/data:rw,size=160m",
            "--tmpfs", "/var/run/postgresql:rw,size=8m", "--tmpfs", "/tmp:rw,size=8m",
            "--memory=256m", "--cpus=0.75", "--pids-limit=80",
            "--security-opt=no-new-privileges", "-e", f"POSTGRES_PASSWORD={password}",
            "postgres:17", "-c", "shared_buffers=24MB")
    wait_for(lambda: command("docker", "exec", postgres, "pg_isready", "-h", "127.0.0.1",
                             "-U", "postgres", check=False).returncode == 0, "PostgreSQL readiness")
    endpoint = command("docker", "port", postgres, "5432/tcp").stdout.decode().strip()
    assert endpoint.startswith("127.0.0.1:") and endpoint[10:].isdigit()

    def sql(database, source, *variables, user="fixture"):
        return command("docker", "exec", "-i", postgres, "psql", "-XAt", "-v", "ON_ERROR_STOP=1",
                       "-U", user, "-d", database, *variables, data=source.encode()).stdout.strip()

    sql("postgres", f"CREATE ROLE fixture LOGIN PASSWORD '{password}';"
        "CREATE DATABASE fixture OWNER fixture; CREATE DATABASE restored OWNER fixture;", user="postgres")
    version = sql("fixture", "SHOW server_version;").decode()
    env = {key: os.environ[key] for key in ("SystemRoot", "WINDIR") if key in os.environ}
    url = f"postgresql://fixture:{password}@{endpoint}"
    env.update(DATABASE_URL=f"{url}/fixture", DATA_DIR=str(scratch), PG_DUMP=str(pg_dump),
               KEMXTRI_SCHEDULE_OWNER="worker", MARKETPLACE_ORIGIN="http://main.localhost",
               ORGANIZER_ORIGIN="http://organizer.localhost", TEMP=str(scratch), TMP=str(scratch),
               HOME=str(scratch), USERPROFILE=str(scratch), HUB_JOBS_NOW="0")

    command(core, "migrate", env=env)
    sql("fixture", (FIXTURE / "legacy-hub.sql").read_text(encoding="utf8"))
    sql("fixture", (FIXTURE / "verify-core-tenants.sql").read_text(encoding="utf8"))
    print("Tenants: two same-tenant assignments accepted, cross-tenant Activity and membership rejected, rolled back")
    bundle = FIXTURE / "restore.kemxtri"
    digest = sha256(bundle.read_bytes()).hexdigest()
    sql("fixture", (FIXTURE / "stage-legacy-bundle.sql").read_text(encoding="utf8"),
        "-v", f"bundle_sha={digest}", "-v", f"bundle_size={bundle.stat().st_size}")
    live = scratch / "files" / "bundles"
    live.mkdir(parents=True)
    shutil.copyfile(bundle, live / f"{digest}.kemxtri")

    now = datetime.now(JAKARTA)
    archive_file = scratch / "age-cases.tar"
    dense_archive = scratch / "dense-cases.tar"
    backups = scratch / "backups"
    backups.mkdir()
    command(sys.executable, "-I", FIXTURE / "stage-backup-age.py", "sparse", archive_file,
            "--now", now.isoformat())
    command(sys.executable, "-I", FIXTURE / "stage-backup-age.py", "dense", dense_archive,
            "--now", now.isoformat())
    check_pending_publication(worker, scratch, env, live, dense_archive, now)
    check_locked_dump_retry(worker, scratch, env, live)
    for fixture_archive in (archive_file, dense_archive):
        with open_tar(fixture_archive) as archive:
            archive.extractall(backups, filter="data")
    due_day = (now - timedelta(days=30)).date().isoformat()
    partial_stage = backups / ".part-backup-unpublished-fixture"
    partial_stage.mkdir()
    due_dump = backups / f"kemxtri-{due_day}.dump"
    partial = partial_stage / due_dump.name
    original = due_dump.read_bytes()
    partial.write_bytes(bytes([original[0] ^ 1]) + original[1:])
    unrelated = "fixture-unrecognized-partial"
    (partial_stage / unrelated).write_bytes(b"preserve unrecognized entry")
    expired_day = (now - timedelta(days=31)).date().isoformat()
    orphan = backups / f".part-backup-{expired_day}-orphan-fixture"
    (orphan / "bundles").mkdir(parents=True)
    (orphan / "bundles" / f"{digest}.kemxtri").write_bytes(b"interrupted bundle copy")
    (orphan / f"kemxtri-{expired_day}.dump").write_bytes(b"interrupted dump")
    truncated = backups / f".part-backup-{expired_day}-truncated-fixture"
    truncated.mkdir()
    (truncated / f"kemxtri-{expired_day}.dump").write_bytes(b"interrupted dump")
    (truncated / f"files-{expired_day}.json").write_bytes(b"{")
    (truncated / f"files-{expired_day}.json.tmp").write_bytes(b"{")
    legacy_day = (now - timedelta(days=32)).date().isoformat()
    legacy = backups / ".part-backup-truncated-legacy-fixture"
    legacy.mkdir()
    legacy_dump = f"kemxtri-{legacy_day}.dump"
    (legacy / legacy_dump).write_bytes(b"interrupted legacy dump")
    (legacy / f"files-{legacy_day}.json").write_bytes(b"{")
    invalid_pending = backups / f"files-{legacy_day}.json.part"
    invalid_pending.write_bytes(b"{")
    unverified = backups / legacy_dump
    unverified.write_bytes(b"unknown legacy generation")
    mixed_day = (now - timedelta(days=33)).date().isoformat()
    mixed_stage = backups / f".part-backup-{mixed_day}-mixed-fixture"
    mixed_stage.mkdir()
    mixed_archive = backups / f"files-{mixed_day}"
    mixed_archive.mkdir()
    mixed_blocker = mixed_archive / "fixture-unrecognized"
    mixed_blocker.write_bytes(b"keep until the synthetic blocker is removed")
    mixed_dump = backups / f"kemxtri-{mixed_day}.dump"
    mixed_dump.write_bytes(b"unknowable canonical generation")
    staged_bytes = b"verified staged dump"
    (mixed_stage / mixed_dump.name).write_bytes(staged_bytes)
    mixed_sha = sha256(staged_bytes).hexdigest()
    (mixed_archive / f".pending-dump-{mixed_sha}").touch()
    mixed_pending = backups / f"files-{mixed_day}.json.part"
    mixed_pending.write_text(json.dumps({
        "dump": mixed_dump.name, "dumpSha256": mixed_sha,
        "dumpSize": len(staged_bytes), "files": [],
    }), encoding="utf8")
    archive_only_day = (now - timedelta(days=34)).date().isoformat()
    archive_only_stage = backups / f".part-backup-{archive_only_day}-archive-fixture"
    archive_only_stage.mkdir()
    archive_only_dump = f"kemxtri-{archive_only_day}.dump"
    (archive_only_stage / archive_only_dump).write_bytes(staged_bytes)
    archive_only_pending = backups / f"files-{archive_only_day}.json.part"
    archive_only_pending.write_text(json.dumps({
        "dump": archive_only_dump, "dumpSha256": mixed_sha,
        "dumpSize": len(staged_bytes), "files": [],
    }), encoding="utf8")
    unrelated_archive = backups / f"files-{archive_only_day}"
    unrelated_archive.mkdir()
    unrelated_asset = unrelated_archive / "archive-unrelated"
    unrelated_asset.write_bytes(b"preserve previous canonical archive")
    expired_manifest = backups / f"files-{expired_day}.json"
    archived_asset = backups / f"files-{expired_day}" / f"{digest}.kemxtri"
    os.link(live / f"{digest}.kemxtri", archived_asset)
    manifest = json.loads(expired_manifest.read_bytes())
    manifest["files"] = [{"sha256": digest, "size": bundle.stat().st_size}]
    expired_manifest.write_text(json.dumps(manifest), encoding="utf8")
    expired_manifest.rename(expired_manifest.with_suffix(".json.part"))
    interrupted = backups / ".part-backup-fixture"
    interrupted.mkdir()
    staged_dump = interrupted / f"kemxtri-{expired_day}.dump"
    (backups / staged_dump.name).rename(staged_dump)
    (backups / f"files-{expired_day}").rename(interrupted / "bundles")
    blocking_file = interrupted / "bundles" / "fixture-unrecognized"
    blocking_file.write_bytes(b"synthetic replacement")
    marker = backups / f"files-{expired_day}.json.expired"

    worker_log = scratch / "worker.log"
    logs = run_service(worker, env, worker_log, PUBLICATION.search, "Worker publication")
    today = PUBLICATION.search(logs).group(1).decode()
    assert b"Maintenance failed job=backup_expiry" in logs
    assert marker.is_file() and blocking_file.is_file() and staged_dump.is_file()
    for age in (29, 30, 31):
        day = (now - timedelta(days=age)).date().isoformat()
        paths = [backups / f"files-{day}.json", backups / f"kemxtri-{day}.dump", backups / f"files-{day}"]
        assert all(path.exists() == (age == 29) for path in paths), age
    assert len(list(backups.glob("files-*.json"))) == 16
    assert (backups / f"files-{today}.json").is_file()
    assert any(backups.glob(f".part-backup-*/{unrelated}"))
    assert not (backups / f"files-{due_day}.json.expired").exists()
    assert not invalid_pending.exists()
    assert not any(backups.glob(f".part-backup-*{legacy.name.removeprefix('.part-backup-')}"))
    assert unverified.read_bytes() == b"unknown legacy generation"
    assert mixed_pending.is_file() and mixed_blocker.is_file()
    assert not archive_only_pending.exists() and not archive_only_stage.exists()
    assert unrelated_asset.read_bytes() == b"preserve previous canonical archive"

    env.pop("HUB_JOBS_NOW")
    blocking_file.unlink()
    mixed_blocker.unlink()
    run_service(worker, env, worker_log,
                lambda _: not marker.exists() and not orphan.exists() and not truncated.exists()
                and not mixed_pending.exists() and not mixed_stage.exists(),
                "Worker retry cleanup")
    assert not interrupted.exists()
    assert not mixed_archive.exists()
    assert mixed_dump.read_bytes() == b"unknowable canonical generation"
    assert not list(backups.glob("*.expired"))
    assert sha256((live / f"{digest}.kemxtri").read_bytes()).hexdigest() == digest

    archived = backups / f"files-{today}"
    verified = scratch / "verified"
    shutil.copytree(archived, verified / "files")
    dump = backups / f"kemxtri-{today}.dump"
    for path in (dump, backups / f"files-{today}.json"):
        shutil.copyfile(path, verified / path.name)
    command(sys.executable, "-I", ROOT / "infra/deployment/prod/verify-backup.py", verified, today)

    command("docker", "exec", "-i", postgres, "pg_restore", "-U", "fixture", "-d", "restored",
            "--exit-on-error", "--single-transaction", data=dump.read_bytes())
    snapshot = (FIXTURE / "legacy-snapshot.sql").read_text(encoding="utf8")
    assert sql("fixture", snapshot) == sql("restored", snapshot)
    restore_data = scratch / "restored-data"
    shutil.copytree(archived, restore_data / "files" / "bundles")
    env.update(DATA_DIR=str(restore_data), DATABASE_URL=f"{url}/restored")
    assert b"Bundles: 1, damaged or missing: 0" in command(core, "verify-files", env=env).stdout
    print(f"PostgreSQL {version}: 16 sets kept including day 29, days 30/31 retired; "
          "publication during blocked expiry, retry and restore verified")
    check_api_log(core, scratch, env)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("core", "worker", "pg-dump"):
        parser.add_argument(f"--{option}", required=True, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    postgres = "kemxtri-f01-10-worker-" + token_hex(6)
    with TemporaryDirectory(prefix="f01-10-worker-") as temporary:
        try:
            smoke(Path(temporary), args.core, args.worker, args.pg_dump, postgres)
        finally:
            command("docker", "stop", "--time", "2", postgres, check=False)
