#!/bin/sh
# Restores a backup into a new isolated project and checks that it starts.
#   usage: restore-check.sh <archive.tar.age> <age identity file>
#   IDP_ENV_FILE      environment file; IDP_SECRETS_DIR must hold the same masterkey
#   IDP_KEEP=true     leave the restored project running for a manual sign-in
set -eu
umask 077

: "${IDP_ENV_FILE:?Set IDP_ENV_FILE}"
archive=${1:?archive}
identity=${2:?age identity file}
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
project="kemxtri-idp-restore-$(date -u +%Y%m%d%H%M%S)-$$"
# A separate network name keeps the check away from the running provider.
export IDP_EDGE_NETWORK="$project-edge"

compose() {
  docker compose -p "$project" --env-file "$IDP_ENV_FILE" -f "$here/compose.yaml" -f "$here/compose.restore.yaml" "$@"
}

work=$(mktemp -d)
finish() {
  status=$?
  rm -rf "$work"
  if [ "${IDP_KEEP:-}" = true ]; then
    echo "Restored project left running: $project"
  else
    compose down --volumes --remove-orphans >/dev/null 2>&1 || echo "Remove project $project by hand" >&2
  fi
  exit "$status"
}
trap finish EXIT

age -d -i "$identity" -o "$work/archive.tar" "$archive"
tar -C "$work" -xf "$work/archive.tar"
(cd "$work" && sha256sum -c SHA256SUMS >/dev/null)

compose up -d --wait idp-postgres
# The empty volume already has the zitadel role and database from init-db.sql.
compose exec -T idp-postgres pg_restore -U postgres -d zitadel --exit-on-error <"$work/zitadel.dump"

counts="SELECT instance_id, count(DISTINCT aggregate_id) FILTER (WHERE aggregate_type = 'user'), count(*)
  FROM eventstore.events2 WHERE instance_id <> '' GROUP BY instance_id ORDER BY instance_id"
compose exec -T idp-postgres psql -XAt -v ON_ERROR_STOP=1 -U postgres -d zitadel -c "$counts" >"$work/restored.txt"
awk -F'|' '
  NR == FNR { users[$1] = $2; events[$1] = $3; expected++; next }
  ($1 in users) && $2 >= users[$1] && $3 >= events[$1] { matched++ }
  END { exit !(expected > 0 && matched == expected) }
' "$work/instances.txt" "$work/restored.txt" || { echo "Restored counts are lower than the backup" >&2; exit 1; }

compose create zitadel-api >/dev/null
compose cp "$work/login-client.pat" zitadel-api:/zitadel/bootstrap/login-client.pat
compose up -d --wait zitadel-api zitadel-login
echo "Restore check passed: $(basename "$archive")"
