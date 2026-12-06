#!/usr/bin/env bash
set -euo pipefail

script=$(cd -- "$(dirname -- "$0")/../.." && pwd)/infra/deployment/prod/release.sh
# Load the production preflight function without running any deployment commands.
source <(sed -n '/^compatible_fallback() {/,/^}/p' "$script")
scratch=$(mktemp -d)
cd "$scratch"
current=releases/1111111111111111111111111111111111111111
prepared=releases/2222222222222222222222222222222222222222
mkdir -p "$current/infra/deployment/prod" "$prepared/infra/deployment/prod"
touch "$prepared/infra/deployment/prod/compose.yaml"
cp "$(dirname "$script")/studio-cutover.sql" "$prepared/infra/deployment/prod/studio-cutover.sql"
verified_config=current-plan
fallback=
fallback_config=

load_layout() { printf '%s\n' "$1"; }
migration_plan() { cat "$1"; }
images_present() { [[ ! -e "$layout.missing-image" ]]; }

printf 'studio|7\nsystem|2\n' > current-plan
expected=$(printf 'studio|7\nstudio|8\nsystem|3\n')
if compatible_fallback "$expected" 2>/dev/null; then
  echo 'Missing fallback passed the migration gate.' >&2
  exit 1
fi
printf '%s\nselected-plan\n' "$prepared" > deploy.fallback
printf 'studio|7\nsystem|2\n' > selected-plan
if compatible_fallback "$expected" 2>/dev/null; then
  echo 'An incompatible fallback passed the migration gate.' >&2
  exit 1
fi
printf '%s\n' "$expected" > selected-plan
touch selected-plan.missing-image
if compatible_fallback "$expected" 2>/dev/null; then
  echo 'A schema-compatible fallback missing a release image passed the migration gate.' >&2
  exit 1
fi
rm selected-plan.missing-image
compatible_fallback "$expected"
[[ $fallback == "$prepared" && $fallback_config == selected-plan ]]

fallback=
fallback_config=
printf '%s\n' "$expected" > current-plan
compatible_fallback "$expected"
[[ -z $fallback && -z $fallback_config ]]
printf 'PASS fallback preflight rejects missing and incompatible releases and selects the prepared writer\n'

export F0108_DEPLOY_FIXTURE="$scratch"
export F0108_OLD=${current##*/}
export F0108_NEXT=${prepared##*/}
touch .env
mkdir -p bin deploy/layouts
sed 's|^cd /opt/kemxtri$|cd -- "$F0108_DEPLOY_FIXTURE"|' "$script" > runner.sh
rm -f deploy.fallback

cat > bin/flock <<'SH'
#!/usr/bin/env bash
exit 0
SH

cat > bin/install <<'SH'
#!/usr/bin/env bash
set -eu
[[ $1 == -d && $2 == -m && $3 == 700 ]]
mkdir -p -- "$4"
SH

cat > bin/python3 <<'SH'
#!/usr/bin/env bash
cat >/dev/null
printf '%s\n' main.fixture organizer.fixture auth.fixture team.fixture
SH

cat > bin/docker <<'SH'
#!/usr/bin/env bash
set -eu
if [[ $1 == image ]]; then
  [[ $* != *fixture-missing-worker* ]]
  if [[ $* == *'--format'* ]]; then printf '%s\n' "${!#}"; fi
  exit
fi
if [[ $1 == inspect ]]; then
  read -r running_revision running_bridge < active
  if [[ $* == *config-hash* ]]; then
    printf 'fixture-web-%s|%s-%s|healthy\n' "$running_revision" "$running_revision" "$running_bridge"
  else
    printf 'healthy\n'
  fi
  exit 0
fi
if [[ $1 == ps ]]; then
  if [[ ${F0108_DRIFT_AT_STOP:-} == true ]]; then echo 'fixture-writer'; fi
  exit 0
fi
if [[ $1 == container ]]; then
  printf 'stop\n' >> trace
  if [[ ${F0108_DRIFT_AT_STOP:-} == true ]]; then echo 'newly-committed-studio-transaction' > studio-state; fi
  exit 0
fi
shift
while [[ $1 == -p || $1 == --env-file || $1 == -f ]]; do
  if [[ $1 == -f ]]; then layout=$2; fi
  shift 2
done
if [[ $1 == config && $2 == --format ]]; then
  printf '%s %s\n' "$KEMXTRI_RELEASE" "${KEMXTRI_COMPATIBILITY_WRITER:-false}"
  exit 0
fi
read -r release bridge < "$layout"
if [[ $release == "$F0108_OLD" ]]; then plan='system|2'; else plan='system|3'; fi
case "$1" in
  config)
    if [[ $2 == --hash ]]; then
      printf 'web %s-%s\n' "$release" "$bridge"
    elif [[ $* == 'config --images web' ]]; then
      printf 'fixture-web-%s\n' "$release"
    else
      printf 'fixture-image\n'
      if [[ $bridge == true && ${F0108_MISSING_FALLBACK_WORKER:-} == true ]]; then
        printf 'fixture-missing-worker\n'
      fi
    fi ;;
  ps)
    if [[ $* == *postgres* ]]; then echo postgres-fixture; fi
    if [[ $* == *web* ]]; then echo web-fixture; fi ;;
  exec)
    if [[ $* == *' -f -' ]]; then cat >/dev/null; cat studio-state; else cat schema; fi ;;
  build | pull) ;;
  run)
    action=${!#}
    case "$action" in
      migration-plan) printf '%s\n' "$plan" ;;
      migrate) printf '%s\n' "$plan" > schema; printf 'migrate\n' >> trace ;;
      verify-schema) [[ $(cat schema) == "$plan" ]] ;;
      validate-config | verify-database) ;;
      *) exit 91 ;;
    esac ;;
  up)
    if [[ ${!#} != postgres ]]; then
      if [[ ${F0108_FAIL_UP:-} == true ]]; then exit 94; fi
      printf '%s %s\n' "$release" "$bridge" > active
      printf 'up %s %s\n' "$release" "$bridge" >> trace
    fi ;;
  *) exit 92 ;;
esac
SH

cat > bin/curl <<'SH'
#!/usr/bin/env bash
set -eu
while [[ $# -gt 1 ]]; do
  case "$1" in
    --dump-header) headers=$2; shift ;;
    --output) body=$2; shift ;;
  esac
  shift
done
case "$1" in
  https://main.fixture/*) app=main ;;
  https://organizer.fixture/*) app=organizer ;;
  https://auth.fixture/*) app=auth ;;
  https://team.fixture/*) app=team ;;
  *) exit 93 ;;
esac
read -r revision _ < active
if [[ $1 == */api/health ]]; then
  printf 'Content-Type: application/json\n' > "$headers"
  printf '{"ok":true}' > "$body"
else
  printf 'Content-Type: text/html\n' > "$headers"
  printf '<html></html>' > "$body"
fi
printf 'X-Kemxtri-Web: %s\nX-Kemxtri-Edge-Release: %s\nX-Kemxtri-Api-Release: %s\n' \
  "$app" "$revision" "$revision" >> "$headers"
printf '200'
SH

chmod +x bin/*
export PATH="$scratch/bin:$PATH"
printf '%s false\n' "$F0108_OLD" > old-layout
read -r old_hash _ < <(sha256sum old-layout)
mv old-layout "deploy/layouts/$old_hash.json"
printf '%s\n\n%s\n\n' "$current" "$old_hash" > deploy.verified
printf '%s\n' 'system|2' > schema
printf '%s\n' 'prepared-studio-transactions' > studio-state
printf '%s false\n' "$F0108_OLD" > active
touch "$current/infra/deployment/prod/compose.yaml" deploy/postgres-roles.sql
domains=(main.fixture organizer.fixture auth.fixture team.fixture)

if bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The normal deploy applied a new schema without a fallback.' >&2
  exit 1
fi
[[ $(cat schema) == 'system|2' && ! -e trace && ! -e deploy.pending ]]
bash runner.sh prepare-fallback "$F0108_NEXT" "${domains[@]}" </dev/null
[[ $(cat schema) == 'system|2' && ! -e trace && -s deploy.fallback ]]
if F0108_MISSING_FALLBACK_WORKER=true bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The release applied migrations while the fallback Worker image was missing.' >&2
  exit 1
fi
[[ $(cat schema) == 'system|2' && ! -e trace && ! -e deploy.pending ]]
if bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The release removed legacy Studio write behavior without a queue reconciliation receipt.' >&2
  exit 1
fi
printf 'studio-cutover-v1\n%032d\t%064d\twriter-upgraded\t1\t1\t%064d\n' 1 2 3 > deploy/studio-drain.tsv
printf '%s\n%s\n\n\ndeploy\n' "$prepared" "$old_hash" > deploy.pending
if bash runner.sh prepare-studio-cutover "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'An unfinished release passed the Studio cutover gate.' >&2
  exit 1
fi
[[ ! -e deploy.studio-cutover && ! -e trace ]]
rm deploy.pending
printf '%s true\n' "$F0108_OLD" > active
if bash runner.sh prepare-studio-cutover "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The live API layout differed from the verified cutover writer.' >&2
  exit 1
fi
[[ ! -e deploy.studio-cutover && ! -e trace ]]
printf '%s false\n' "$F0108_OLD" > active
bash runner.sh prepare-studio-cutover "$F0108_NEXT" "${domains[@]}" </dev/null
[[ $(cat schema) == 'system|2' && ! -e trace && -s deploy.studio-cutover ]]
cp deploy/studio-drain.tsv approved-studio-drain.tsv
printf '%032d\t%064d\twriter-upgraded\t0\t0\t%064d\n' 4 5 6 >> deploy/studio-drain.tsv
if bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The release accepted an inventory different from its Studio cutover receipt.' >&2
  exit 1
fi
[[ $(cat schema) == 'system|2' && ! -e trace && ! -e deploy.pending ]]
mv approved-studio-drain.tsv deploy/studio-drain.tsv
printf '%s\n' 'unstaged-studio-transactions' > studio-state
if bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The release accepted a Studio receipt from a different transaction snapshot.' >&2
  exit 1
fi
[[ $(cat schema) == 'system|2' && ! -e trace && ! -e deploy.pending ]]
bash runner.sh prepare-studio-cutover "$F0108_NEXT" "${domains[@]}" </dev/null
if F0108_DRIFT_AT_STOP=true bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null 2>/dev/null; then
  echo 'The release migrated despite an outstanding Studio transaction at shutdown.' >&2
  exit 1
fi
[[ $(cat schema) == 'system|2' && -s deploy.pending && $(grep -c '^migrate$' trace || true) == 0 ]]
bash runner.sh rollback
[[ $(cat active) == "$F0108_OLD false" && ! -e deploy.pending ]]
bash runner.sh prepare-studio-cutover "$F0108_NEXT" "${domains[@]}" </dev/null
printf 'PASS Studio cutover is gated by the linked writer, layout, inventory and transaction snapshot\n'
bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null
[[ $(cat schema) == 'system|3' && $(cat active) == "$F0108_NEXT false" ]]
[[ $(sed -n '2p' deploy.verified) == "$prepared" ]]
# Model termination between persisting the verified layout and removing the deploy journal.
verified_layout=$(sed -n '3p' deploy.verified)
compatible_layout=$(sed -n '4p' deploy.verified)
printf '%s\n%s\n%s\n%s\n%s\n' "$prepared" "$verified_layout" "$prepared" "$compatible_layout" deploy > deploy.pending
if F0108_FAIL_UP=true bash runner.sh rollback; then
  echo 'Fixture rollback startup failure was unexpectedly accepted.' >&2
  exit 1
fi
[[ $(sed -n '1p' deploy.pending) == "$prepared" && $(sed -n '2p' deploy.pending) == "$compatible_layout" && $(sed -n '5p' deploy.pending) == rollback ]]
bash runner.sh rollback
[[ $(cat active) == "$F0108_NEXT true" && $(grep -c '^migrate$' trace) == 1 ]]
printf 'PASS verified deploy retries failed rollback with the same prepared compatibility writer\n'

printf '%s\n\n%s\n\n' "$current" "$old_hash" > deploy.verified
printf '%s\n' 'system|2' > schema
printf '%s false\n' "$F0108_OLD" > active
if F0108_FAIL_UP=true bash runner.sh deploy "$F0108_NEXT" "${domains[@]}" </dev/null; then
  echo 'Fixture startup failure was unexpectedly accepted.' >&2
  exit 1
fi
[[ $(cat schema) == 'system|3' && -s deploy.pending ]]
if F0108_FAIL_UP=true bash runner.sh rollback; then
  echo 'Fixture fallback startup failure was unexpectedly accepted.' >&2
  exit 1
fi
[[ $(sed -n '3p' deploy.pending) == "$prepared" ]]
bash runner.sh rollback
[[ $(cat active) == "$F0108_NEXT true" && ! -e deploy.pending ]]
printf 'PASS pending rollback retains the compatible writer across failed startup and retry\n'
