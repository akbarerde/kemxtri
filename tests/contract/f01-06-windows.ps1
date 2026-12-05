param(
    [Parameter(Mandatory)]
    [ValidateSet('Console', 'Studio')]
    [string] $App,

    [Parameter(Mandatory)]
    [uri] $Origin,

    [switch] $PrepareOnly
)

$ErrorActionPreference = 'Stop'
$serverUrl = $Origin.GetLeftPart([UriPartial]::Authority)
if ($Origin.AbsoluteUri -ne "$serverUrl/" -or $serverUrl -notmatch '^http://127\.0\.0\.1:[1-9][0-9]{0,4}$') {
    throw 'Use the isolated fixture Organizer origin at http://127.0.0.1:<port>.'
}

$workspace = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).ProviderPath
$name = $App.ToLowerInvariant()
$binary = Join-Path $workspace "target/release/kemxtri-$name.exe"
if (-not $PrepareOnly) {
    $null = Get-Item -LiteralPath $binary
    $fixture = Invoke-WebRequest -Uri "$serverUrl/" -UseBasicParsing -TimeoutSec 5 -MaximumRedirection 0
    if ($fixture.Headers['x-kemxtri-fixture'] -ne 'f01-06') {
        throw 'The Organizer origin did not identify itself as the F01-06 fixture.'
    }
}

$data = Join-Path ([IO.Path]::GetTempPath()) ("kemxtri-f0106-$name-" + [guid]::NewGuid().ToString('n'))
$null = New-Item -ItemType Directory -Path $data
$settings = ConvertTo-Json -InputObject @{serverUrl = $serverUrl} -Compress
[IO.File]::WriteAllText((Join-Path $data 'settings.json'), $settings, [Text.UTF8Encoding]::new($false))

$processId = $null
$build = $null
if (-not $PrepareOnly) {
    $build = (Get-FileHash -Algorithm SHA256 -LiteralPath $binary).Hash
    $launch = [System.Diagnostics.ProcessStartInfo]::new($binary)
    $launch.UseShellExecute = $false
    $launch.WorkingDirectory = Split-Path -Parent $binary
    $launch.EnvironmentVariables['KEMXTRI_DATA_DIR'] = $data
    $processId = [System.Diagnostics.Process]::Start($launch).Id
}

[PSCustomObject]@{
    App = $App
    DataDirectory = $data
    Executable = $binary
    BuildSha256 = $build
    ProcessId = $processId
}
