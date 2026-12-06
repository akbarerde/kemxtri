#!/usr/bin/env bash
set -euo pipefail

project=kemxtri-f0105-restore
directory=$(cd -- "$(dirname -- "$0")" && pwd -P)
restore_env=$(realpath -e -- "$1")
source_dir=$(realpath -e -- "$2")
day=$3
export POSTGRES_INIT_FILE="$directory/../../docker/postgres-roles.sql"
export KEMXTRI_RELEASE=local
umask 077
scratch=$(mktemp -d)
lock_id=
trap 'if [[ -n $lock_id ]]; then docker container rm "$lock_id" >/dev/null; fi; rm -rf -- "$scratch"' EXIT
: > "$scratch/empty.env"
docker compose -p "$project" --env-file "$restore_env" -f "$directory/compose.yaml" \
  config --format json > "$scratch/compose.json"

restore() {
  docker compose -p "$project" --env-file "$scratch/empty.env" -f "$scratch/compose.json" "$@"
}

python3 -c '
import json, re, sys
from urllib.parse import urlsplit

c = json.load(sys.stdin)
project = sys.argv[1]
try:
    if c["name"] != project:
        raise ValueError()
    for key, volume in c["volumes"].items():
        if volume["name"] != f"{project}_{key}" or volume.get("external") or volume.get("driver_opts"):
            raise ValueError()
    for service, volume, path in [
        ("postgres", "pgdata", "/var/lib/postgresql/data"),
        ("web", "prod_data", "/data"),
        ("worker", "prod_data", "/data"),
    ]:
        mounts = [m for m in c["services"][service]["volumes"] if m["target"] == path]
        if len(mounts) != 1 or mounts[0]["type"] != "volume" or mounts[0]["source"] != volume:
            raise ValueError()
    edge = c["services"]["caddy"]
    if any(p.get("host_ip") != "127.0.0.1" for p in edge["ports"]):
        raise ValueError()
    https_ports = [int(p["published"]) for p in edge["ports"] if p["target"] == 443 and p["protocol"] == "tcp"]
    if len(https_ports) != 1 or not 1 <= https_ports[0] <= 65535:
        raise ValueError()
    https_suffix = "" if https_ports[0] == 443 else f":{https_ports[0]}"
    keys = ("MARKETPLACE", "ORGANIZER", "AUTH", "TEAM")
    domains = [edge["environment"][f"{key}_DOMAIN"] for key in keys]
    if len(set(domains)) != 4 or any(not re.fullmatch(r"[a-z0-9-]+\.localhost", d) for d in domains):
        raise ValueError()
    for service in ("web", "worker"):
        url = urlsplit(c["services"][service]["environment"]["DATABASE_URL"])
        if url.hostname != "postgres" or url.path != "/kemxtri" or url.port not in (None, 5432) or url.query:
            raise ValueError()
    web = c["services"]["web"]["environment"]
    worker = c["services"]["worker"]["environment"]
    if (
        web["DATA_DIR"] != "/data"
        or worker["DATA_DIR"] != "/data"
        or any(web.get(key) for key in ("GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET", "RESEND_WEBHOOK_SECRET"))
        or any(worker.get(key) for key in ("RESEND_API_KEY", "MAIL_FROM"))
    ):
        raise ValueError()
    for key, domain in zip(keys[:2], domains[:2], strict=True):
        if web[f"{key}_ORIGIN"].rstrip("/") != f"https://{domain}{https_suffix}":
            raise ValueError()
except (KeyError, TypeError, ValueError):
    sys.exit("Restore rehearsal requires isolated project volumes, loopback ingress, and the fixture database and providers.")
' "$project" < "$scratch/compose.json"

if ! lock_id=$(docker container create --pull never --network none --read-only \
  --name "$project-lock" --tmpfs /var/lib/postgresql/data postgres:17); then
  echo 'Could not lock the restore project. Check for another rehearsal and a local postgres:17 image.' >&2
  exit 1
fi
volumes=$(docker volume ls --format '{{.Name}}')
if grep -q "^${project}_" <<< "$volumes"; then
  echo 'Restore rehearsal requires a fresh project without existing Compose volumes.' >&2
  exit 1
fi

python3 "$directory/verify-backup.py" "$source_dir" "$day" --bundle-list > "$scratch/bundles"
restore build
restore up -d --wait postgres
restore run -T --rm --no-deps --user root --volume "$source_dir/files:/restore-files:ro" --entrypoint sh web -ec '
  mkdir -p /data/files/bundles
  while IFS= read -r bundle; do
    cp --remove-destination "/restore-files/$bundle" /data/files/bundles/
  done
  chown -R 1000:1000 /data/files/bundles
' < "$scratch/bundles"
restore exec -T postgres pg_restore -U kemxtri -d kemxtri --clean --if-exists --single-transaction < "$source_dir/kemxtri-$day.dump"
restore run --rm --no-deps web verify-files
restore run --rm --no-deps web migrate
restore up -d --wait
