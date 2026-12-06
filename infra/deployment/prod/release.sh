#!/usr/bin/env bash
set -euo pipefail

cd /opt/kemxtri
umask 077
exec 9>deploy.lock
flock -n 9
if [[ -f deploy.recovery ]]; then
  echo 'A cross-version recovery is active. Adopt the recovered database and bundle volume before releasing again.' >&2
  exit 1
fi
if [[ -f deploy.restore ]]; then
  echo 'A database restore is unfinished. Verify the restored bundles and restart the deployment before releasing again.' >&2
  exit 1
fi
mkdir -p releases
install -d -m 700 deploy/layouts
scratch=$(mktemp -d releases/.deploy.XXXXXX)
trap 'rm -rf -- "$scratch"' EXIT
: > "$scratch/empty.env"

mode=$1
shift

current=
previous=
verified_config=
previous_config=
fallback=
fallback_config=
if [[ -f deploy.verified ]]; then
  { read -r current; read -r previous; read -r verified_config; read -r previous_config || true; } < deploy.verified
elif [[ -f src/infra/deployment/prod/compose.yaml ]]; then
  current=src
  if [[ -f src.old/infra/deployment/prod/compose.yaml ]]; then previous=src.old; fi
fi

render() {
  local checkout=$1 environment=${2:-"$scratch/release.env"}
  KEMXTRI_RELEASE="${checkout##*/}" docker compose -p kemxtri-prod --env-file "$environment" \
    -f "$checkout/infra/deployment/prod/compose.yaml" config --format json
}

config_hash() {
  local sum
  sum=$(sha256sum < "$1") || return 1
  printf '%s\n' "${sum%% *}"
}

load_layout() {
  local hash=$1 file="deploy/layouts/$1.json"
  if [[ ! $hash =~ ^[0-9a-f]{64}$ || ! -f $file || $(config_hash "$file") != "$hash" ]]; then
    echo 'The recorded release configuration is missing or damaged.' >&2
    return 1
  fi
  printf '%s\n' "$file"
}

compose() {
  docker compose -p kemxtri-prod --env-file "$scratch/empty.env" -f "$layout" "$@"
}

images_present() {
  local images image
  images=$(compose config --images "$@") && [[ -n $images ]] || return 1
  while IFS= read -r image; do
    docker image inspect "$image" >/dev/null 2>&1 || return 1
  done <<< "$images"
}

retain_active_images() {
  local layout=$1 services service image container used id
  if images_present; then return 0; fi
  services=$(python3 -c '
import json, sys
for key, service in json.load(sys.stdin)["services"].items():
    print(key, service["image"])
' < "$layout") || return 1
  while read -r service image; do
    if docker image inspect "$image" >/dev/null 2>&1; then continue; fi
    container=$(compose ps -q "$service") && [[ -n $container ]] || return 1
    read -r used id < <(docker inspect --format '{{.Config.Image}} {{.Image}}' "$container") || return 1
    [[ $used == "$image" && $id =~ ^sha256:[0-9a-f]{64}$ ]] || return 1
    docker image tag "$id" "$image" || return 1
  done <<< "$services"
  images_present
}

schema_history() {
  compose exec -T postgres psql -XwAt -v ON_ERROR_STOP=1 -U kemxtri -d kemxtri \
    -c 'SELECT module, version FROM public.schema_migrations ORDER BY module, version'
}

migration_plan() {
  local layout=$1
  compose run -T --rm --no-deps --pull never web migration-plan
}

studio_cutover_state() {
  compose exec -T postgres psql -XwAtq -v ON_ERROR_STOP=1 -U kemxtri -d kemxtri \
    -f - < "$target/infra/deployment/prod/studio-cutover.sql"
}

verify_live_studio_writer() {
  local layout writer expected image config health service expected_config
  layout=$(load_layout "$verified_config") || return 1
  writer=$(compose ps --status running -q web) && [[ -n $writer ]] || return 1
  expected=$(compose config --images web) && [[ -n $expected ]] || return 1
  expected=$(docker image inspect --format '{{.Id}}' "$expected") || return 1
  IFS='|' read -r image config health < <(docker inspect --format \
    '{{.Image}}|{{index .Config.Labels "com.docker.compose.config-hash"}}|{{if .State.Health}}{{.State.Health.Status}}{{else}}running{{end}}' \
    "$writer") || return 1
  [[ $image == "$expected" ]] || return 1
  if [[ $current == releases/* ]]; then
    read -r service expected_config < <(compose config --hash web) || return 1
    [[ $service == web && -n $expected_config && $config == "$expected_config" && $health == healthy ]]
  else
    [[ $health == healthy || $health == running ]] || return 1
    docker inspect --format '{{json .Config.Env}}' "$writer" | python3 -c '
import json, pathlib, sys
model = json.loads(pathlib.Path(sys.argv[1]).read_text())
expected = model["services"]["web"].get("environment", {})
running = dict(item.split("=", 1) for item in json.load(sys.stdin))
sys.exit(0 if all(running.get(key) == value for key, value in expected.items()) else 1)
' "$layout"
  fi
}

studio_cutover_receipt() {
  local state inventory
  inventory=deploy/studio-drain.tsv
  # One row per old writer, using opaque device and recovery references only.
  # The operator verifies the replacement and reconciles the saved local queue.
  if ! awk -F '\t' '
    NR == 1 {
      none = $0 == "studio-cutover-v1-no-writers"
      if (!none && $0 != "studio-cutover-v1") exit 1
      next
    }
    none { exit 1 }
    NF != 6 || length($1) != 32 || $1 !~ /^[0-9a-f]+$/ || seen[$1]++ ||
    length($2) != 64 || $2 !~ /^[0-9a-f]+$/ || $3 != "writer-upgraded" ||
    $4 !~ /^[0-9]+$/ || $5 !~ /^[0-9]+$/ || length($6) != 64 || $6 !~ /^[0-9a-f]+$/ { exit 1 }
    END { if (!none && NR < 2) exit 1 }
  ' "$inventory"; then
    echo 'Record the verified Studio upgrade and drained or carried queue for each writer in deploy/studio-drain.tsv.' >&2
    return 1
  fi
  state=$(studio_cutover_state) && [[ -n $state ]] || return 1
  printf '%s\n' "$current" "$verified_config" "$target" "$layout_hash" "$fallback" "$fallback_config" \
    "$(config_hash "$inventory")" "$state"
}

compatible_fallback() {
  local expected=$1 actual
  if [[ $current == releases/* && -n $verified_config ]]; then
    local active_layout
    active_layout=$(load_layout "$verified_config") || return 1
    if (layout=$active_layout; images_present) &&
      actual=$(migration_plan "$active_layout" 2>/dev/null) && [[ -n $actual && $actual == "$expected" ]]; then
      return 0
    fi
  fi
  if [[ ! -s deploy.fallback ]]; then
    echo 'Prepare a compatible fallback release before migrating this database.' >&2
    return 1
  fi
  { read -r fallback; read -r fallback_config; } < deploy.fallback
  if [[ ! $fallback =~ ^releases/[0-9a-f]{40}$ || ! -f $fallback/infra/deployment/prod/compose.yaml ]]; then
    echo 'The prepared fallback release is missing.' >&2
    return 1
  fi
  local selected
  selected=$(load_layout "$fallback_config") || return 1
  if ! (layout=$selected; images_present); then
    echo 'The prepared fallback is missing one or more release images.' >&2
    return 1
  fi
  if ! actual=$(migration_plan "$selected") || [[ -z $actual || $actual != "$expected" ]]; then
    echo 'The prepared fallback does not support the candidate schema.' >&2
    return 1
  fi
}

capture_legacy() {
  local layout="$scratch/legacy.json" service container
  if [[ ! -r .env.legacy ]]; then
    echo 'Save the live legacy environment to .env.legacy before replacing .env.' >&2
    return 1
  fi
  render "$current" .env.legacy > "$layout"
  for service in postgres web caddy; do
    container=$(compose ps -q "$service")
    [[ -n $container ]]
    docker container inspect "$container" > "$scratch/live-$service.json"
  done
  python3 - "$layout" "$scratch" > "$scratch/legacy-pinned.json" <<'PY'
import json, pathlib, re, sys

layout, scratch = map(pathlib.Path, sys.argv[1:])
model = json.loads(layout.read_text())
for key, service in model["services"].items():
    live, = json.loads((scratch / f"live-{key}.json").read_text())
    env = dict(item.split("=", 1) for item in live["Config"]["Env"])
    expected = service.get("environment", {})
    health = live["State"].get("Health", {}).get("Status", "healthy")
    if not live["State"]["Running"] or health != "healthy" or any(
        env.get(name) != value for name, value in expected.items()
    ):
        sys.exit(f"The saved legacy configuration does not match the healthy {key} container.")
    image = live["Image"]
    if not re.fullmatch(r"sha256:[0-9a-f]{64}", image):
        sys.exit(f"The {key} legacy image ID is unavailable.")
    service["image"] = image
json.dump(model, sys.stdout)
PY
  mv -T "$scratch/legacy-pinned.json" "$layout"
  images_present
  schema_history > "$scratch/legacy-schema"
  test -s "$scratch/legacy-schema"
}

stop_running() {
  local service ids
  local -a containers
  for service in worker web; do
    ids=$(docker ps -q --filter label=com.docker.compose.project=kemxtri-prod \
      --filter label=com.docker.compose.oneoff=False \
      --filter "label=com.docker.compose.service=$service")
    if [[ -n $ids ]]; then
      mapfile -t containers <<< "$ids"
      docker container stop --signal SIGINT --timeout 300 "${containers[@]}"
    fi
  done
}

header_is() {
  tr -d '\r' < "$scratch/headers" | grep -Fxi -- "$1: $2" >/dev/null
}

request() {
  local status
  status=$(curl -q -fsS --max-time 5 --dump-header "$scratch/headers" \
    --output "$scratch/body" --write-out '%{http_code}' -- "$1") || return 1
  [[ $status == 200 ]]
}

check_host() {
  local app=$1 origin="https://$2" revision=${target##*/}
  request "$origin/" || return 1
  grep -Eiq '^Content-Type: text/html([;[:space:]]|$)' "$scratch/headers" || return 1
  if [[ $target == releases/* ]]; then
    header_is X-Kemxtri-Web "$app" && header_is X-Kemxtri-Edge-Release "$revision" || return 1
  fi
  request "$origin/api/health" || return 1
  if [[ $target == releases/* ]]; then
    header_is X-Kemxtri-Web "$app" && header_is X-Kemxtri-Edge-Release "$revision" &&
      header_is X-Kemxtri-Api-Release "$revision" || return 1
  fi
  [[ $(cat "$scratch/body") == '{"ok":true}' ]]
}

check_ingress() {
  failed=()
  for i in "${!apps[@]}"; do
    check_host "${apps[$i]}" "${domains[$i]}" || failed+=("${domains[$i]}")
  done
  (( ${#failed[@]} == 0 ))
}

worker_healthy() {
  local worker
  worker=$(compose ps -q worker) && [[ -n $worker ]] &&
    [[ $(docker inspect --format '{{.State.Health.Status}}' "$worker") == healthy ]]
}

if [[ $mode == deploy || $mode == prepare-fallback || $mode == prepare-studio-cutover ]]; then
  if [[ $mode == prepare-fallback ]]; then export KEMXTRI_COMPATIBILITY_WRITER=true; fi
  cp .env "$scratch/release.env"
  revision=$1
  shift
  [[ $revision =~ ^[0-9a-f]{40}$ ]]
  target="releases/$revision"
  if [[ ! -d $target ]]; then
    mkdir "$scratch/source"
    tar -xf - -C "$scratch/source"
    test -f "$scratch/source/infra/deployment/prod/compose.yaml"
    mv -T "$scratch/source" "$target"
  else
    cat >/dev/null
  fi
elif [[ $mode == rollback ]]; then
  if [[ -f deploy.pending ]]; then
    target=$current
    layout_hash=$verified_config
    {
      read -r pending_target; read -r pending_layout
      read -r pending_fallback || true
      read -r pending_fallback_config || true
      read -r pending_mode || true
    } < deploy.pending
    fallback=$pending_fallback
    fallback_config=$pending_fallback_config
    if [[ $pending_mode == rollback ]]; then
      target=$pending_target
      layout_hash=$pending_layout
    elif [[ $pending_target == "$current" && $pending_layout == "$verified_config" ]]; then
      target=$previous
      layout_hash=$previous_config
    elif [[ -n $pending_fallback ]]; then
      layout=$(load_layout "$layout_hash")
      if [[ $target == releases/* ]]; then
        running_schema_compatible() { compose run -T --rm --no-deps --pull never web verify-schema; }
      else
        running_schema_compatible() {
          [[ -s deploy.legacy-schema && $(schema_history) == "$(cat deploy.legacy-schema)" ]]
        }
      fi
      if ! running_schema_compatible; then
        target=$pending_fallback
        layout_hash=$pending_fallback_config
      fi
    fi
  else
    target=$previous
    layout_hash=$previous_config
  fi
  if [[ -z $target || ! -f $target/infra/deployment/prod/compose.yaml ]]; then
    echo 'No recorded rollback release is available.' >&2
    exit 1
  fi
else
  exit 2
fi

export POSTGRES_INIT_FILE="$PWD/deploy/postgres-roles.sql"
if [[ $mode == deploy && ! -f $POSTGRES_INIT_FILE ]]; then
  mkdir -p deploy
  cp "$target/infra/docker/postgres-roles.sql" "$POSTGRES_INIT_FILE"
fi

apps=(main organizer auth team)
if [[ $target == src || $target == src.old ]]; then apps=(main organizer); fi
domains=()
if [[ $mode == deploy || $mode == prepare-fallback || $mode == prepare-studio-cutover ]]; then
  layout="$scratch/compose.json"
  render "$target" > "$layout"
  layout_hash=$(config_hash "$layout")
  domains=("$@")
else
  layout=$(load_layout "$layout_hash")
fi

validated_domains=$(python3 -c '
import json, sys

services = json.load(sys.stdin)["services"]
edge = services["caddy"]["environment"]
api = services["web"]["environment"]
keys = ("MARKETPLACE", "ORGANIZER", "AUTH", "TEAM")[:int(sys.argv[1])]
expected = sys.argv[2:]
domains = [edge[f"{key}_DOMAIN"].lower() for key in keys]
if expected and domains != expected:
    sys.exit("The configured Caddy domains differ from the release probe hosts.")
for key, domain in zip(keys, domains, strict=True):
    if key in ("MARKETPLACE", "ORGANIZER") and api[f"{key}_ORIGIN"].rstrip("/") != "https://" + domain:
        sys.exit(f"The configured {key} origin differs from its Caddy domain.")
    print(domain)
' "${#apps[@]}" "${domains[@]}" < "$layout")
mapfile -t domains <<< "$validated_domains"

if [[ $mode == deploy && $target == "$current" && $layout_hash == "$verified_config" && ! -f deploy.pending ]] &&
  worker_healthy && check_ingress; then
  if ! retain_active_images "$layout"; then
    echo 'The verified container images could not be recovered locally.' >&2
    exit 1
  fi
  printf 'Already verified %s on %s\n' "$target" "${domains[*]}"
  exit 0
fi

cutover_state=
if [[ $mode == deploy || $mode == prepare-fallback || $mode == prepare-studio-cutover ]]; then
  if [[ $current == releases/* ]]; then
    active_layout=$(load_layout "$verified_config")
    if ! retain_active_images "$active_layout"; then
      echo 'Restore the verified release images before deploying another release.' >&2
      exit 1
    fi
  fi
  if [[ ! -f $target/.built ]] || ! images_present caddy web worker; then
    compose build
    images_present caddy web worker
    touch "$target/.built"
  fi
  if ! images_present postgres; then compose pull postgres; fi
  compose run -T --rm --no-deps --pull never web validate-config
  database=$(compose ps --status running -q postgres)
  if [[ -n $database ]]; then
    compose run -T --rm --no-deps --pull never web verify-database
  fi

  expected_plan=$(migration_plan "$layout")
  test -n "$expected_plan"
  if [[ $mode == prepare-fallback ]]; then
    mv -T "$layout" "deploy/layouts/$layout_hash.json"
    printf '%s\n%s\n' "$target" "$layout_hash" > "$scratch/fallback"
    mv -T "$scratch/fallback" deploy.fallback
    printf 'Prepared compatibility writer %s\n' "$target"
    exit 0
  fi
  if [[ -n $current ]]; then compatible_fallback "$expected_plan"; fi

  if [[ $current == src && ! -f deploy.verified ]]; then
    capture_legacy
    verified_config=$(config_hash "$scratch/legacy.json")
    mv -T "$scratch/legacy.json" "deploy/layouts/$verified_config.json"
    mv -T "$scratch/legacy-schema" deploy.legacy-schema
    printf '%s\n\n%s\n\n' "$current" "$verified_config" > "$scratch/verified"
    mv -T "$scratch/verified" deploy.verified
    previous=
  fi
  live_plan=
  if [[ -n $current && $'\n'$expected_plan$'\n' == *$'\nsystem|3\n'* ]]; then
    if [[ -z $database ]]; then
      echo 'Start the existing PostgreSQL service so its Studio cutover state can be verified.' >&2
      exit 1
    fi
    live_plan=$(schema_history)
    test -n "$live_plan"
  fi
  if [[ -n $live_plan && $'\n'$live_plan$'\n' != *$'\nsystem|3\n'* ]]; then
    if [[ -e deploy.pending ]]; then
      echo 'Resolve the pending release before verifying the Studio cutover source writer.' >&2
      exit 1
    fi
    if ! verify_live_studio_writer; then
      echo 'The healthy live Studio writer does not match its verified release and layout.' >&2
      exit 1
    fi
    if [[ $mode == prepare-studio-cutover ]]; then
      studio_cutover_receipt > "$scratch/studio-cutover"
      mv -T "$scratch/studio-cutover" deploy.studio-cutover
      printf 'Recorded Studio cutover readiness for %s\n' "$target"
      exit 0
    fi
    if [[ ! -s deploy.studio-cutover ]] || ! studio_cutover_receipt > "$scratch/studio-cutover" ||
      ! cmp -s deploy.studio-cutover "$scratch/studio-cutover"; then
      echo 'Verify the Studio upgrade and queue reconciliation before migrating to system v3.' >&2
      exit 1
    fi
    cutover_state=$(tail -n 1 "$scratch/studio-cutover")
  elif [[ $mode == prepare-studio-cutover ]]; then
    echo 'Studio cutover readiness applies only before a running legacy database migrates to system v3.' >&2
    exit 1
  fi
  mv -T "$layout" "deploy/layouts/$layout_hash.json"
  layout="deploy/layouts/$layout_hash.json"
fi

if [[ $mode == rollback ]]; then
  if ! images_present; then
    echo 'The recorded rollback images must be present locally.' >&2
    exit 1
  fi
  if [[ $target == releases/* ]]; then
    compose run --rm --no-deps web verify-schema
  else
    if [[ ! -s deploy.legacy-schema ]] || [[ $(schema_history) != "$(cat deploy.legacy-schema)" ]]; then
      echo 'The legacy schema does not match. Use the cross-version restore procedure.' >&2
      exit 1
    fi
  fi
fi

printf '%s\n%s\n%s\n%s\n%s\n' "$target" "$layout_hash" "$fallback" "$fallback_config" "$mode" > "$scratch/pending"
mv -T "$scratch/pending" deploy.pending
stop_running
if [[ $mode == deploy ]]; then
  if [[ -n $cutover_state && $(studio_cutover_state) != "$cutover_state" ]]; then
    echo 'Studio transactions changed after cutover verification. Roll back to the verified writer and reconcile the queue again.' >&2
    exit 1
  fi
  compose up -d --wait --wait-timeout 120 postgres
  compose run --rm --no-deps web migrate
fi
if [[ $mode == rollback ]]; then pull=(--pull never); else pull=(); fi
compose up -d --no-build --wait --wait-timeout 120 --remove-orphans "${pull[@]}"

deadline=$((SECONDS + 120))
while ! check_ingress; do
  if (( SECONDS >= deadline )); then
    printf 'Release %s did not pass HTTPS verification on: %s\n' "$target" "${failed[*]}" >&2
    exit 1
  fi
  sleep 2
done

if [[ $target != "$current" || $layout_hash != "$verified_config" ]]; then
  previous=$current
  previous_config=$verified_config
  if [[ $mode == deploy && -n $fallback ]]; then
    previous=$fallback
    previous_config=$fallback_config
  fi
fi
printf '%s\n%s\n%s\n%s\n' "$target" "$previous" "$layout_hash" "$previous_config" > "$scratch/verified"
mv -T "$scratch/verified" deploy.verified
rm -f deploy.pending
printf 'Verified %s on %s\n' "$target" "${domains[*]:0:${#apps[@]}}"
