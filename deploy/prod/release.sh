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
if [[ -f deploy.verified ]]; then
  { read -r current; read -r previous; read -r verified_config; read -r previous_config || true; } < deploy.verified
elif [[ -f src/deploy/prod/compose.yaml ]]; then
  current=src
  if [[ -f src.old/deploy/prod/compose.yaml ]]; then previous=src.old; fi
fi

render() {
  local checkout=$1 environment=${2:-"$scratch/release.env"}
  KEMXTRI_RELEASE="${checkout##*/}" docker compose -p kemxtri-prod --env-file "$environment" \
    -f "$checkout/deploy/prod/compose.yaml" config --format json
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

if [[ $mode == deploy ]]; then
  cp .env "$scratch/release.env"
  revision=$1
  shift
  [[ $revision =~ ^[0-9a-f]{40}$ ]]
  target="releases/$revision"
  if [[ ! -d $target ]]; then
    mkdir "$scratch/source"
    tar -xf - -C "$scratch/source"
    test -f "$scratch/source/deploy/prod/compose.yaml"
    mv -T "$scratch/source" "$target"
  else
    cat >/dev/null
  fi
elif [[ $mode == rollback ]]; then
  if [[ -f deploy.pending ]]; then
    target=$current
    layout_hash=$verified_config
  else
    target=$previous
    layout_hash=$previous_config
  fi
  if [[ -z $target || ! -f $target/deploy/prod/compose.yaml ]]; then
    echo 'No recorded rollback release is available.' >&2
    exit 1
  fi
else
  exit 2
fi

export POSTGRES_INIT_FILE="$PWD/deploy/postgres-roles.sql"
if [[ $mode == deploy && ! -f $POSTGRES_INIT_FILE ]]; then
  mkdir -p deploy
  cp "$target/deploy/prod/roles.sql" "$POSTGRES_INIT_FILE"
fi

apps=(main organizer auth team)
if [[ $target == src || $target == src.old ]]; then apps=(main organizer); fi
domains=()
if [[ $mode == deploy ]]; then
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

if [[ $mode == deploy ]]; then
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

  if [[ $current == src && ! -f deploy.verified ]]; then
    capture_legacy
    verified_config=$(config_hash "$scratch/legacy.json")
    mv -T "$scratch/legacy.json" "deploy/layouts/$verified_config.json"
    mv -T "$scratch/legacy-schema" deploy.legacy-schema
    printf '%s\n\n%s\n\n' "$current" "$verified_config" > "$scratch/verified"
    mv -T "$scratch/verified" deploy.verified
    previous=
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

printf '%s\n%s\n' "$target" "$layout_hash" > "$scratch/pending"
mv -T "$scratch/pending" deploy.pending
stop_running
if [[ $mode == deploy ]]; then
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
fi
printf '%s\n%s\n%s\n%s\n' "$target" "$previous" "$layout_hash" "$previous_config" > "$scratch/verified"
mv -T "$scratch/verified" deploy.verified
rm -f deploy.pending
printf 'Verified %s on %s\n' "$target" "${domains[*]:0:${#apps[@]}}"
