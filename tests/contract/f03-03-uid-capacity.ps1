# F03-03 contract: QR UID capacity reservation on a fresh PostgreSQL 17 container with
# synthetic Studio history. Usage (from the repo root, one cargo job per host):
#   $env:CARGO_BUILD_JOBS = '1'; ./tests/contract/f03-03-uid-capacity.ps1
$ErrorActionPreference = 'Stop'
$tag = [guid]::NewGuid().ToString('N').Substring(0, 12)
$pgName = "kemxtri-f03-03-$tag"
$pgStarted = $false

try {
    $password = [guid]::NewGuid().ToString('N')
    $env:POSTGRES_PASSWORD = $password
    docker run --rm -d --name $pgName --publish 127.0.0.1::5432 --env POSTGRES_PASSWORD postgres:17 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Starting disposable PostgreSQL failed' }
    $pgStarted = $true
    for ($i = 0; $i -lt 60; $i++) {
        docker exec $pgName pg_isready -h 127.0.0.1 -U postgres -q
        if ($LASTEXITCODE -eq 0) { break }
        Start-Sleep -Milliseconds 500
    }
    if ($LASTEXITCODE -ne 0) { throw 'Disposable PostgreSQL never became ready' }
    docker exec $pgName psql -v ON_ERROR_STOP=1 -U postgres -c 'CREATE DATABASE f03_03_uid' -c 'CREATE DATABASE f03_03_wipe' | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Creating the isolated databases failed' }
    $pgPort = (docker port $pgName '5432/tcp').Split(':')[-1].Trim()
    $env:KEMXTRI_F03_03_DATABASE_URL = "postgres://postgres:${password}@127.0.0.1:${pgPort}/f03_03_uid"
    $env:KEMXTRI_F01_03_DATABASE_URL = "postgres://postgres:${password}@127.0.0.1:${pgPort}/f03_03_wipe"
    "PostgreSQL $(docker exec $pgName psql -U postgres -At -c 'SHOW server_version')"

    cargo test --locked -j 1 -p kemxtri-api --test f03_03_uid_capacity -- --ignored --nocapture
    if ($LASTEXITCODE -ne 0) { throw 'UID capacity reservation test failed' }
    # The import reset recreates the Studio schema and must keep the registry guard.
    cargo test --locked -j 1 -p kemxtri-api --lib -- --ignored f01_03_import_wipe
    if ($LASTEXITCODE -ne 0) { throw 'Import wipe test failed' }
    'PASS F03-03: two-connection capacity, shortage rollback, Studio registry guard and import reset'
} finally {
    if ($pgStarted) { docker stop $pgName | Out-Null }
}
