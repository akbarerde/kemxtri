# F03-01 contract: catalog migration, legacy price reconciliation and offer guards on a
# fresh PostgreSQL 17 container with synthetic data. Usage (from the repo root):
#   cargo build --locked -p kemxtri-api --bin kemxtri-api
#   ./tests/contract/f03-01-catalog.ps1 target/debug/kemxtri-api.exe
param([Parameter(Mandatory = $true)][string] $CoreExe)
$ErrorActionPreference = 'Stop'
$CoreExe = (Resolve-Path -LiteralPath $CoreExe).Path
$tag = [guid]::NewGuid().ToString('N').Substring(0, 12)
$pgName = "kemxtri-f03-01-$tag"
$runRoot = Join-Path $env:TEMP $pgName
New-Item -ItemType Directory -Path $runRoot | Out-Null
$pgStarted = $false
$core = $null

function Invoke-Sql([string] $Sql, [switch] $Scalar) {
    $out = docker exec $pgName psql -v ON_ERROR_STOP=1 -U postgres -d f03_catalog -At -c $Sql
    if ($LASTEXITCODE -ne 0) { throw "SQL failed: $Sql" }
    $out
}
function Start-Core([string] $Name) {
    $script:stdout = Join-Path $runRoot "$Name-out.log"
    $script:stderr = Join-Path $runRoot "$Name-err.log"
    $script:core = Start-Process -FilePath $CoreExe -WorkingDirectory $runRoot -PassThru -WindowStyle Hidden `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    for ($i = 0; $i -lt 60; $i++) {
        if ($core.HasExited) { throw "Core exited during startup ($Name)" }
        try { Invoke-RestMethod -Uri "$origin/api/health" -TimeoutSec 1 | Out-Null; return } catch { Start-Sleep -Milliseconds 500 }
    }
    throw "Core did not become healthy ($Name)"
}
function Stop-Core {
    if ($script:core -and -not $script:core.HasExited) { Stop-Process -Id $script:core.Id; $script:core.WaitForExit() }
}
function Invoke-Quote([string] $Material) {
    $body = ConvertTo-Json -InputObject @(@{ material = $Material; quantity = 100; qr = $true; number = $true }) -Compress
    Invoke-RestMethod -Uri "$origin/api/organizer/quote" -Method Post -ContentType 'application/json' -Body $body
}

try {
    $env:POSTGRES_PASSWORD = [guid]::NewGuid().ToString('N')
    docker run --rm -d --name $pgName --publish 127.0.0.1::5432 --env POSTGRES_PASSWORD postgres:17 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Starting disposable PostgreSQL failed' }
    $pgStarted = $true
    for ($i = 0; $i -lt 60; $i++) {
        docker exec $pgName pg_isready -h 127.0.0.1 -U postgres -q
        if ($LASTEXITCODE -eq 0) { break }
        Start-Sleep -Milliseconds 500
    }
    if ($LASTEXITCODE -ne 0) { throw 'Disposable PostgreSQL never became ready' }
    $pgPort = (docker port $pgName '5432/tcp').Split(':')[-1].Trim()
    $rolePassword = [guid]::NewGuid().ToString('N')
    docker exec $pgName psql -v ON_ERROR_STOP=1 -U postgres -c "CREATE ROLE f03_runtime LOGIN PASSWORD '$rolePassword'" -c 'CREATE DATABASE f03_catalog OWNER f03_runtime' | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Creating the isolated role and database failed' }
    "PostgreSQL $(Invoke-Sql 'SHOW server_version')"

    $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, 0)
    $listener.Start(); $apiPort = $listener.LocalEndpoint.Port; $listener.Stop()
    $env:KEMXTRI_F03_01_DATABASE_URL = "postgres://f03_runtime:${rolePassword}@127.0.0.1:${pgPort}/f03_catalog"
    $env:DATABASE_URL = $env:KEMXTRI_F03_01_DATABASE_URL
    $env:HOST = '127.0.0.1'; $env:PORT = "$apiPort"; $env:DATA_DIR = $runRoot
    $env:FILES_DIR = Join-Path $runRoot 'files'
    $env:ORGANIZER_ORIGIN = "http://127.0.0.1:$apiPort"; $env:MARKETPLACE_ORIGIN = 'http://localhost:3002'
    $env:TRUST_PROXY = 'false'
    $origin = $env:ORGANIZER_ORIGIN

    # 1. Fresh migration, then simulate a database that stopped at F01-03 and still holds a legacy price.
    Start-Core 'fresh'
    $ledger = Invoke-Sql "SELECT string_agg(module || ':' || version, ',' ORDER BY module, version) FROM public.schema_migrations WHERE module <> 'catalog'"
    Stop-Core
    if ((Invoke-Sql "SELECT count(*) FROM public.schema_migrations WHERE module = 'catalog' AND version = 1") -ne '1') { throw 'catalog v1 was not recorded' }
    Invoke-Sql "INSERT INTO organizer.price_tables (version, json, state, saved_at_ms, changed_by, changed_at_ms) VALUES (9, jsonb_build_object('version',9,'materials',jsonb_build_array(jsonb_build_object('name','Art Paper','tiers',jsonb_build_array(jsonb_build_object('minQty',1,'priceRp',1234)),'minimumQty',1,'gramsPer100',80)),'publishedAtMs',123,'qrRp',0,'numberRp',0,'leadDays',5,'quoteAbove',1000), 'published',123,'import',123)" | Out-Null
    # The F03-02 design tables reference these tables; CASCADE reports them as a NOTICE.
    Invoke-Sql "SET client_min_messages = warning; DROP TABLE catalog.print_template_approvals, catalog.product_variants, catalog.print_template_revisions CASCADE; DELETE FROM public.schema_migrations WHERE module = 'catalog'" | Out-Null
    Start-Core 'upgrade'
    if ((Get-Content $stdout | Select-String -Pattern 'Applied migration catalog v1').Count -ne 1) { throw 'catalog v1 was not applied on upgrade' }
    $old = Invoke-RestMethod -Uri "$origin/api/organizer/prices"
    if ($old.version -ne 9 -or $old.materials[0].tiers[0].priceRp -ne 1234) { throw 'Catalog migration changed the legacy tariff' }
    $after = Invoke-Sql "SELECT string_agg(module || ':' || version, ',' ORDER BY module, version) FROM public.schema_migrations WHERE module <> 'catalog'"
    if ($after -ne $ledger) { throw "Upgrade changed the earlier ledger: $after" }
    "PASS upgrade from F01-03 ledger: catalog v1 added once, earlier migrations untouched, legacy version 9 tariff still served"
    Stop-Core
    Start-Core 'rerun'
    if ((Get-Content $stdout | Select-String -Pattern 'Applied migration catalog').Count -ne 0) { throw 'Migration is not idempotent' }
    Invoke-Sql 'DELETE FROM organizer.price_tables WHERE version = 9' | Out-Null
    "PASS second start applies zero catalog steps"

    # 2. Database assertions and the legacy facade on the same fixture.
    cargo test --locked -j 1 -p kemxtri-organizer --test f03_01_catalog -- --ignored reconciles_published_prices
    if ($LASTEXITCODE -ne 0) { throw 'F03-01 PostgreSQL assertions failed' }
    $prices = Invoke-RestMethod -Uri "$origin/api/organizer/prices"
    if ($prices.version -ne 3 -or $prices.materials.Count -ne 2) { throw 'Legacy price route changed after publication' }
    $quote = Invoke-Quote 'Baseline Paper'
    if (-not $quote.ok -or $quote.quote.totalRp -ne 165000 -or $quote.quote.lines[0].unitRp -ne 1650) { throw 'Legacy quote baseline changed' }
    "PASS Core legacy HTTP: version $($prices.version), quote $($quote.quote.lines[0].unitRp) IDR/unit and $($quote.quote.totalRp) IDR total"

    # 3. Identical version 2 payload reimported with --wipe must not revive old approvals.
    $payload = Join-Path $runRoot 'version-2.json'
    $source = Join-Path $runRoot 'synthetic-reimport.db'
    (Invoke-Sql 'SELECT json FROM catalog.legacy_price_tables WHERE version = 2') | Set-Content -LiteralPath $payload -Encoding UTF8
    $make = "const {DatabaseSync}=require('node:sqlite');const fs=require('node:fs');const db=new DatabaseSync(process.argv[2]);" +
        "db.exec('CREATE TABLE portal_price_tables(version INTEGER PRIMARY KEY, json TEXT, state TEXT, saved_at_ms INTEGER)');" +
        "const j=JSON.stringify(JSON.parse(fs.readFileSync(process.argv[1],'utf8').replace(/^\uFEFF/,'')));" +
        "db.prepare('INSERT INTO portal_price_tables VALUES (?,?,?,?)').run(2,j,'published',150000);db.close()"
    node -e $make $payload $source
    if ($LASTEXITCODE -ne 0) { throw 'Creating the synthetic SQLite source failed' }
    $hash = "SELECT md5(string_agg(to_jsonb(v)::text, '|' ORDER BY id)) FROM catalog.product_variants v; SELECT md5(string_agg(to_jsonb(t)::text, '|' ORDER BY variant_id, revision)) FROM catalog.print_template_revisions t; SELECT md5(string_agg(to_jsonb(a)::text, '|' ORDER BY variant_id, revision, feature_combination, closure_side, printer_profile)) FROM catalog.print_template_approvals a"
    $before = Invoke-Sql $hash
    Invoke-Sql "UPDATE organizer.price_tables SET changed_by = 'import'" | Out-Null
    if ($env:DATABASE_URL -notmatch '^postgres://f03_runtime:[a-f0-9]+@127\.0\.0\.1:\d+/f03_catalog$') { throw 'Wipe guard: not the synthetic database' }
    & $CoreExe import --sqlite $source --modules organizer --wipe
    if ($LASTEXITCODE -ne 0) { throw 'Organizer reimport failed' }
    if ((($before -join '|') -ne ((Invoke-Sql $hash) -join '|'))) { throw 'Organizer reimport changed catalog records' }
    $row = Invoke-Sql "SELECT p.version, p.json = v.approved_price, g.generation, v.approved_price_generation FROM catalog.legacy_price_tables p CROSS JOIN catalog.product_variants v CROSS JOIN audit.target_generations g WHERE v.id = 'paper-art' AND g.target_type = 'organizer.price_tables'"
    if ($row -ne '2|t|1|0') { throw "Projection or generation mismatch: $row" }
    $reimport = Invoke-Quote ' art PAPER '
    if (-not $reimport.ok -or $reimport.quote.totalRp -ne 190000) { throw 'Legacy quote failed after --wipe' }
    cargo test --locked -j 1 -p kemxtri-organizer --test f03_01_catalog -- --ignored reimported_source
    if ($LASTEXITCODE -ne 0) { throw 'Post-reimport catalog assertions failed' }
    "PASS organizer --wipe: identical catalog checksums, identical payload at generation 1 offers nothing from generation 0 approvals, legacy quote Rp190.000"
    "Logs: $runRoot"
} catch {
    if ($stderr -and (Test-Path -LiteralPath $stderr)) { Get-Content $stderr -Tail 16 }
    throw
} finally {
    Stop-Core
    if ($pgStarted) { docker stop $pgName | Out-Null }
}
