param([string] $Container = 'kemxtri-dev-postgres-1', [string] $DatabaseUser = 'kemxtri')

$ErrorActionPreference = 'Stop'
$repo = Join-Path $PSScriptRoot '../../../../..'
$accounts = Get-Content -Raw -Encoding utf8 (Join-Path $repo 'services/core/api/src/auth/schema.sql')
$organizer = Get-Content -Raw -Encoding utf8 (Join-Path $repo 'services/core/modules/organizer/src/infrastructure/migrations.rs')
$steps = [regex]::Matches($organizer, '(?s)\(\s*[12],\s*"([^"]+)"')
if ($steps.Count -ne 2) { throw 'Expected organizer migrations 1 and 2' }
$legacy = Get-Content -Raw -Encoding utf8 (Join-Path $repo 'services/core/modules/organizer/tests/fixtures/f02-01-legacy.sql')
$migrations = Join-Path $repo 'services/core/migrations'
$hubData = Get-Content -Raw -Encoding utf8 (Join-Path $migrations '202612050001_hub_data.sql')
$ddl = Get-Content -Raw -Encoding utf8 (Join-Path $migrations '202612050002_organizer_legacy_profiles.sql')
$backfill = Get-Content -Raw -Encoding utf8 (Join-Path $migrations '202612050002_organizer_legacy_profiles_backfill.sql')
$before = @'
CREATE TEMP VIEW current_source AS SELECT
    (SELECT jsonb_agg(to_jsonb(u) ORDER BY id) FROM accounts.users u) AS accounts,
    (SELECT jsonb_agg(to_jsonb(r) ORDER BY id) FROM identity.user_refs r) AS identity_refs,
    (SELECT jsonb_agg(to_jsonb(p) ORDER BY user_id) FROM organizer.profiles p) AS profiles,
    (SELECT jsonb_agg(to_jsonb(o) ORDER BY id) FROM organizers.organizers o) AS organizers,
    (SELECT jsonb_agg(to_jsonb(m) ORDER BY id) FROM organizers.memberships m) AS memberships,
    (SELECT jsonb_agg(to_jsonb(p) ORDER BY membership_id, permission)
       FROM organizers.membership_permissions p) AS permissions;
CREATE TEMP TABLE source_before AS TABLE current_source;
'@
$assertBackfill = @'
DO $assert$
BEGIN
    IF EXISTS (TABLE current_source EXCEPT TABLE source_before)
        OR (SELECT count(*) FROM organizers.legacy_profiles) <> 5
        OR (SELECT count(*) FROM organizers.legacy_profiles b
            JOIN organizer.profiles p ON p.user_id = b.legacy_user_id
            WHERE to_jsonb(b) - 'legacy_user_id' = to_jsonb(p) - 'user_id') <> 5
        OR (SELECT count(*) FROM audit.audit_logs a
            JOIN organizers.legacy_profiles b ON b.legacy_user_id = a.target_ref ->> 'legacy_user_id'
            WHERE actor_id = 'migration:organizer_onboarding'
                AND reason = 'legacy_profile_backfill'
                AND target_type = 'organizers.legacy_profiles'
                AND action = 'insert'
                AND target_ref - 'audit_generation' - 'legacy_user_id' = '{}'::jsonb) <> 5
    THEN
        RAISE EXCEPTION 'Backfill changed source, tenant grants, or audit totals';
    END IF;
END
$assert$;
'@
$sql = @(
    "SELECT 'postgresql=' || current_setting('server_version');"
    'CREATE SCHEMA accounts;', $accounts,
    'CREATE SCHEMA organizer;', $steps[0].Groups[1].Value, $steps[1].Groups[1].Value,
    'BEGIN;', $hubData, 'COMMIT;',
    'BEGIN;', $ddl, $backfill,
    'CREATE TEMP TABLE empty_backfill (rows bigint CHECK (rows = 0));',
    'INSERT INTO empty_backfill SELECT count(*) FROM organizers.legacy_profiles;',
    'ROLLBACK;',
    $legacy,
    @'
INSERT INTO organizers.organizers (id) VALUES
    ('a2100000-0000-4000-8000-000000000002'), ('b2100000-0000-4000-8000-000000000002');
INSERT INTO organizers.memberships (id, organizer_id, user_id, revoked_at)
SELECT 'a2100000-0000-4000-8000-000000000003'::uuid, 'a2100000-0000-4000-8000-000000000002'::uuid, id, NULL
FROM identity.user_refs WHERE legacy_user_id = 'a2100000-0000-4000-8000-000000000001'
UNION ALL
SELECT 'b2100000-0000-4000-8000-000000000003', 'b2100000-0000-4000-8000-000000000002', id, now()
FROM identity.user_refs WHERE legacy_user_id = 'legacy-beta';
INSERT INTO organizers.membership_permissions VALUES ('a2100000-0000-4000-8000-000000000003', 'activities.create');
DO $assert$
BEGIN
    IF NOT EXISTS (SELECT FROM identity.user_refs WHERE id::text = legacy_user_id)
        OR (SELECT count(*) FROM organizers.memberships) <> 2 THEN
        RAISE EXCEPTION 'Expected a preserved UUID and two preexisting memberships';
    END IF;
END
$assert$;
'@,
    $before,
    'BEGIN;', "DELETE FROM identity.user_refs WHERE legacy_user_id = 'legacy-disabled';", $ddl,
    '\set ON_ERROR_STOP off', $backfill, '\set backfill_error :SQLSTATE', '\set ON_ERROR_STOP on',
    'ROLLBACK;',
    @'
CREATE TEMP TABLE expected_failure (state text CHECK (state = '23503'));
INSERT INTO expected_failure VALUES (:'backfill_error');
DO $assert$
BEGIN
    IF to_regclass('organizers.legacy_profiles') IS NOT NULL
        OR EXISTS (TABLE current_source EXCEPT TABLE source_before)
        OR EXISTS (SELECT FROM audit.audit_logs WHERE target_type = 'organizers.legacy_profiles')
    THEN
        RAISE EXCEPTION 'Failed backfill left changes behind';
    END IF;
END
$assert$;
'@,
    'BEGIN;', $ddl, $backfill, 'COMMIT;', $assertBackfill,
    'BEGIN;', "UPDATE organizer.profiles SET version = version + 1 WHERE user_id = 'legacy-beta';",
    $backfill,
    'CREATE TEMP TABLE unchanged_version (version bigint CHECK (version = 4));',
    "INSERT INTO unchanged_version SELECT version FROM organizers.legacy_profiles WHERE legacy_user_id = 'legacy-beta';",
    'ROLLBACK;', $assertBackfill,
    'BEGIN;', $backfill, 'COMMIT;', $assertBackfill,
    'BEGIN;', "DELETE FROM accounts.users WHERE id = 'legacy-disabled';",
    'CREATE TEMP TABLE retention_check (remaining bigint CHECK (remaining = 0));',
    "INSERT INTO retention_check SELECT count(*) FROM organizers.legacy_profiles WHERE legacy_user_id = 'legacy-disabled';",
    'ROLLBACK;', $assertBackfill,
    "SELECT 'backfill=5/5 accounts=8/8 memberships=2/2 grants=1/1 rollback=23503 retry=0 audit=5 cascade=true';"
) -join "`n"

$database = 'f02_01_fixture_' + [guid]::NewGuid().ToString('N')
docker exec $Container createdb -w -U $DatabaseUser $database
if ($LASTEXITCODE -ne 0) { throw 'Could not create disposable database' }
try {
    $sql | docker exec -i $Container psql -X -w -qtA -U $DatabaseUser -d $database -v ON_ERROR_STOP=1
    if ($LASTEXITCODE -ne 0) { throw 'PostgreSQL rehearsal failed' }
} finally {
    docker exec $Container dropdb -w -U $DatabaseUser $database
    if ($LASTEXITCODE -ne 0) { throw 'Could not remove disposable database' }
}
