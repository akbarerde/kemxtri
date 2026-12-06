#!/bin/sh
# Writes one encrypted backup of the identity provider database.
#   IDP_ENV_FILE        environment file of the running project
#   IDP_BACKUP_DIR      destination folder
#   IDP_AGE_RECIPIENT   public age key (age1...); the private key stays offline
#   IDP_PROJECT         compose project, default kemxtri-idp
# The masterkey is deliberately not part of the archive.
set -eu
umask 077

: "${IDP_ENV_FILE:?Set IDP_ENV_FILE}"
: "${IDP_BACKUP_DIR:?Set IDP_BACKUP_DIR}"
: "${IDP_AGE_RECIPIENT:?Set IDP_AGE_RECIPIENT}"
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
project=${IDP_PROJECT:-kemxtri-idp}

compose() {
  docker compose -p "$project" --env-file "$IDP_ENV_FILE" -f "$here/compose.yaml" "$@"
}

command -v age >/dev/null || { echo "age is required" >&2; exit 1; }
mkdir -p "$IDP_BACKUP_DIR"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The archive is named by the time before the dump. Recovery treats every later
# security event as missing from the restored database.
stamp=$(date -u +%Y%m%dT%H%M%SZ)

# Counted before the dump, so a restore must hold at least these.
counts="SELECT instance_id, count(DISTINCT aggregate_id) FILTER (WHERE aggregate_type = 'user'), count(*)
  FROM eventstore.events2 WHERE instance_id <> '' GROUP BY instance_id ORDER BY instance_id"
compose exec -T idp-postgres psql -XAt -v ON_ERROR_STOP=1 -U postgres -d zitadel -c "$counts" >"$work/instances.txt"
compose exec -T idp-postgres pg_dumpall -U postgres --globals-only >"$work/globals.sql"
compose exec -T idp-postgres pg_dump -U postgres -Fc zitadel >"$work/zitadel.dump"
compose images --format json zitadel-api >"$work/image.json"
# The login UI token is only written when the instance is first created.
compose cp zitadel-api:/zitadel/bootstrap/login-client.pat "$work/login-client.pat"

files="globals.sql zitadel.dump instances.txt image.json login-client.pat"
# shellcheck disable=SC2086 # The list holds fixed names without spaces.
(cd "$work" && sha256sum $files >SHA256SUMS)
# shellcheck disable=SC2086
tar -C "$work" -cf "$work/archive.tar" $files SHA256SUMS
archive="$IDP_BACKUP_DIR/idp-$stamp.tar.age"
age -r "$IDP_AGE_RECIPIENT" -o "$archive.partial" "$work/archive.tar"
mv "$archive.partial" "$archive"

# Keep 14 days. Copies on the owner's computer follow their own retention.
find "$IDP_BACKUP_DIR" -name 'idp-*.tar.age' -mtime +14 -delete
echo "$archive"
